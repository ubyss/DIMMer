//! Acesso ao SMBus da placa-mãe pelo driver PawnIO, sem outro programa.
//!
//! O driver só atende administradores e só executa módulos assinados. O módulo
//! `SmbusPIIX4.bin` (placas AMD) fica ao lado do app.

use crate::ram::Barramento;
use std::io::{self, ErrorKind};
use std::ptr::{null, null_mut};
use windows_sys::core::w;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath};

const MODULO: &str = "SmbusPIIX4.bin";
/// Porta em que as placas AMD ligam os pentes de memória.
const PORTA: u64 = 0;

const ESCREVER: u64 = 0;
const LER: u64 = 1;
const DADO_BYTE: u64 = 2;
const DADO_WORD: u64 = 3;

type FnAbrir = unsafe extern "system" fn(*mut HANDLE) -> i32;
type FnCarregar = unsafe extern "system" fn(HANDLE, *const u8, usize) -> i32;
type FnExecutar = unsafe extern "system" fn(
    HANDLE,
    *const u8,
    *const u64,
    usize,
    *mut u64,
    usize,
    *mut usize,
) -> i32;
type FnFechar = unsafe extern "system" fn(HANDLE) -> i32;

fn erro(tipo: ErrorKind, msg: impl Into<String>) -> io::Error {
    io::Error::new(tipo, msg.into())
}

fn falha(etapa: &str, hr: i32) -> io::Error {
    let hr = hr as u32;
    let tipo = match hr {
        0x8007_0005 => ErrorKind::PermissionDenied,
        0x8007_0002 | 0x8007_0003 => ErrorKind::NotFound, // driver parado ou ausente
        0x8007_0032 => ErrorKind::Unsupported,            // outra placa-mãe
        _ => ErrorKind::Other,
    };
    erro(tipo, format!("{etapa}: erro 0x{hr:08X}"))
}

/// Endereço da DLL dentro de Arquivos de Programas, onde só administradores
/// escrevem. Não usa variável de ambiente porque o app roda elevado.
fn carregar_dll() -> io::Result<HMODULE> {
    unsafe {
        let mut p = null_mut();
        if SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, null_mut(), &mut p) != 0 {
            return Err(erro(ErrorKind::NotFound, "pasta Arquivos de Programas não encontrada"));
        }
        let n = (0..).take_while(|&i| *p.add(i) != 0).count();
        let mut c = std::slice::from_raw_parts(p, n).to_vec();
        c.extend("\\PawnIO\\PawnIOLib.dll\0".encode_utf16());
        let h = LoadLibraryExW(c.as_ptr(), null_mut(), 0);
        if h.is_null() {
            return Err(erro(ErrorKind::NotFound, "PawnIO não está instalado"));
        }
        Ok(h)
    }
}

unsafe fn funcao(dll: HMODULE, nome: &[u8]) -> io::Result<unsafe extern "system" fn() -> isize> {
    GetProcAddress(dll, nome.as_ptr())
        .ok_or_else(|| erro(ErrorKind::NotFound, "versão do PawnIO não compatível"))
}

pub struct Smbus {
    driver: HANDLE,
    /// Trava que os programas de monitoramento usam para dividir o SMBus.
    trava: HANDLE,
    executar: FnExecutar,
    fechar: FnFechar,
}

impl Smbus {
    pub fn abrir() -> io::Result<Self> {
        let caminho = std::env::current_exe()?.with_file_name(MODULO);
        let modulo = std::fs::read(&caminho)
            .map_err(|e| erro(ErrorKind::Other, format!("{}: {e}", caminho.display())))?;
        let dll = carregar_dll()?;
        unsafe {
            let abrir: FnAbrir = std::mem::transmute(funcao(dll, b"pawnio_open\0")?);
            let carregar: FnCarregar = std::mem::transmute(funcao(dll, b"pawnio_load\0")?);
            let executar: FnExecutar = std::mem::transmute(funcao(dll, b"pawnio_execute\0")?);
            let fechar: FnFechar = std::mem::transmute(funcao(dll, b"pawnio_close\0")?);

            let nome = w!("Global\\Access_SMBUS.HTP.Method");
            let mut trava = CreateMutexW(null(), 0, nome);
            if trava.is_null() {
                trava = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, nome);
            }
            if trava.is_null() {
                return Err(erro(ErrorKind::PermissionDenied, "sem acesso à trava do SMBus"));
            }
            let mut driver = null_mut();
            let hr = abrir(&mut driver);
            if hr != 0 {
                CloseHandle(trava);
                return Err(falha("abrir o PawnIO", hr));
            }
            // A partir daqui o Drop fecha tudo.
            let s = Smbus { driver, trava, executar, fechar };
            let hr = carregar(driver, modulo.as_ptr(), modulo.len());
            if hr != 0 {
                return Err(falha("carregar o módulo SMBus", hr));
            }
            Ok(s)
        }
    }

    fn chamar(&self, nome: &[u8], entrada: &[u64], saida: &mut [u64]) -> io::Result<()> {
        let mut n = 0;
        let hr = unsafe {
            (self.executar)(
                self.driver,
                nome.as_ptr(),
                entrada.as_ptr(),
                entrada.len(),
                saida.as_mut_ptr(),
                saida.len(),
                &mut n,
            )
        };
        if hr == 0 {
            Ok(())
        } else {
            Err(falha("SMBus", hr))
        }
    }

    /// Uma transferência com a trava na mão. A porta é conferida toda vez,
    /// porque outro programa pode tê-la trocado, e volta para a anterior no fim.
    fn transferir(&self, entrada: &[u64]) -> io::Result<u64> {
        let r = unsafe { WaitForSingleObject(self.trava, 5000) };
        if r != WAIT_OBJECT_0 && r != WAIT_ABANDONED {
            return Err(erro(ErrorKind::TimedOut, "SMBus ocupado por outro programa"));
        }
        let mut porta = [PORTA];
        let mut dado = [0u64];
        let r = self
            .chamar(b"ioctl_piix4_port_sel\0", &[PORTA], &mut porta)
            .and_then(|_| self.chamar(b"ioctl_smbus_xfer\0", entrada, &mut dado));
        if porta[0] != PORTA {
            let _ = self.chamar(b"ioctl_piix4_port_sel\0", &porta, &mut [0]);
        }
        unsafe { ReleaseMutex(self.trava) };
        r.map(|_| dado[0])
    }
}

impl Barramento for Smbus {
    fn ler_byte(&mut self, end: u8, reg: u8) -> io::Result<u8> {
        self.transferir(&[end as u64, LER, reg as u64, DADO_BYTE]).map(|v| v as u8)
    }
    fn ler_word(&mut self, end: u8, reg: u8) -> io::Result<u16> {
        self.transferir(&[end as u64, LER, reg as u64, DADO_WORD]).map(|v| v as u16)
    }
    fn escrever(&mut self, end: u8, reg: u8, valor: u8) -> io::Result<()> {
        self.transferir(&[end as u64, ESCREVER, reg as u64, DADO_BYTE, valor as u64]).map(|_| ())
    }
    fn pausa(&mut self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

impl Drop for Smbus {
    fn drop(&mut self) {
        unsafe {
            (self.fechar)(self.driver);
            CloseHandle(self.trava);
        }
    }
}

