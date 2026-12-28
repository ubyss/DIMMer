//! Controle direto da luz da memória Kingston Fury DDR5 pelo SMBus.

use std::io::{self, ErrorKind};
use windows_sys::Win32::System::SystemInformation::{GetSystemFirmwareTable, RSMB};

const SPD: u8 = 0x50;
const LUZ: u8 = 0x60;
const LEDS: u8 = 12;
const MODELOS: [u8; 4] = [0x10, 0x11, 0x12, 0x15];

const REG_MODELO: u8 = 0x06;
const REG_TRANSACAO: u8 = 0x08;
const REG_MODO: u8 = 0x09;
const REG_INDICE: u8 = 0x0B;
const REG_BRILHO: u8 = 0x20;
const REG_QTD_PENTES: u8 = 0x27;
const REG_CORES: u8 = 0x50;

const COMECAR: u8 = 0x53;
const APLICAR: u8 = 0x44;
/// Cor fixa por LED, sem efeito.
const MODO_DIRETO: u8 = 0x10;

/// O que a luz da RAM deve mostrar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Luz {
    pub ligada: bool,
    /// 0x00BBGGRR: mesmo formato do Windows.
    pub cor: u32,
    /// 1 a 100.
    pub brilho: u32,
}

impl Luz {
    fn nivel(self) -> u8 {
        if self.ligada {
            self.brilho.clamp(1, 100) as u8
        } else {
            0
        }
    }
}

pub trait Barramento {
    fn ler_byte(&mut self, end: u8, reg: u8) -> io::Result<u8>;
    fn ler_word(&mut self, end: u8, reg: u8) -> io::Result<u16>;
    fn escrever(&mut self, end: u8, reg: u8, valor: u8) -> io::Result<()>;
    fn pausa(&mut self, ms: u64);
}

fn erro(tipo: ErrorKind, msg: impl Into<String>) -> io::Error {
    io::Error::new(tipo, msg.into())
}

/// Confere na tabela SMBIOS se todos os pentes são DDR5 da Kingston. Só depois
/// disso o app escreve nos endereços de luz.
fn so_kingston_ddr5(tabela: &[u8]) -> bool {
    let (mut p, mut pentes) = (0, 0);
    while p + 4 <= tabela.len() {
        let (tipo, tam) = (tabela[p], tabela[p + 1] as usize);
        if tam < 4 || p + tam > tabela.len() {
            break;
        }
        let campos = &tabela[p..p + tam];
        // Os textos vêm depois dos campos e terminam com dois zeros.
        let textos = &tabela[p + tam..];
        let Some(fim) = textos.windows(2).position(|w| w == [0, 0]) else { break };
        if tipo == 17 && tam > 0x17 && campos[0x0C..0x0E] != [0, 0] {
            let i = (campos[0x17] as usize).wrapping_sub(1);
            let fabricante = textos[..fim].split(|&b| b == 0).nth(i).unwrap_or(&[]);
            let nome = String::from_utf8_lossy(fabricante).to_lowercase();
            if campos[0x12] != 34 || !nome.contains("kingston") {
                return false;
            }
            pentes += 1;
        }
        p += tam + fim + 2;
    }
    pentes > 0
}

fn memoria_compativel() -> bool {
    unsafe {
        let n = GetSystemFirmwareTable(RSMB, 0, std::ptr::null_mut(), 0);
        let mut b = vec![0u8; n as usize];
        let n = GetSystemFirmwareTable(RSMB, 0, b.as_mut_ptr().cast(), n) as usize;
        b.len() >= n && n > 8 && so_kingston_ddr5(&b[8..n])
    }
}

pub struct Ram<B> {
    bus: B,
    pentes: Vec<u8>,
    /// Último valor enviado a cada registro, igual em todos os pentes.
    enviado: [Option<u8>; 256],
}

impl Ram<crate::pawnio::Smbus> {
    pub fn abrir() -> io::Result<Self> {
        if !memoria_compativel() {
            return Err(erro(ErrorKind::Unsupported, "a memória não é Kingston DDR5"));
        }
        Ram::achar(crate::pawnio::Smbus::abrir()?)
    }
}

impl<B: Barramento> Ram<B> {
    fn achar(bus: B) -> io::Result<Self> {
        let mut r = Ram { bus, pentes: Vec::new(), enviado: [None; 256] };
        let mut motivos = Vec::new();
        for i in 0..8 {
            // Basta o chip SPD responder: o valor lido depende da página que o
            // último programa deixou selecionada, e o SMBIOS já disse que os
            // pentes são Kingston DDR5.
            match r.tentar(|b| b.ler_byte(SPD + i, 0)) {
                Ok(v) => motivos.push(format!("SPD {i}={v:02X}")),
                Err(e) => {
                    motivos.push(format!("SPD {i}: {e}"));
                    continue;
                }
            }
            match r.identificar(LUZ + i) {
                Ok(()) => r.pentes.push(LUZ + i),
                Err(e) => motivos.push(format!("luz {i}: {e}")),
            }
        }
        if r.pentes.is_empty() {
            let msg = format!("nenhum pente controlável ({})", motivos.join("; "));
            return Err(erro(ErrorKind::Other, msg));
        }
        Ok(r)
    }

    /// O controlador de luz às vezes não responde de primeira.
    fn tentar<T>(&mut self, f: impl Fn(&mut B) -> io::Result<T>) -> io::Result<T> {
        let mut r = f(&mut self.bus);
        for i in 1..=5 {
            if r.is_ok() {
                break;
            }
            self.bus.pausa(10 * i);
            r = f(&mut self.bus);
        }
        r
    }

    fn ler(&mut self, end: u8, reg: u8) -> io::Result<u8> {
        self.tentar(|b| match b.ler_word(end, reg)? {
            // Linha solta: o controlador estava ocupado e não respondeu.
            0xFFFF => Err(erro(ErrorKind::TimedOut, format!("0x{end:02X} ocupado"))),
            // O valor vem no byte alto.
            v => Ok((v >> 8) as u8),
        })
    }

    fn identificar(&mut self, end: u8) -> io::Result<()> {
        self.tentar(|b| b.escrever(end, REG_TRANSACAO, COMECAR))?;
        self.bus.pausa(10);
        let lido = self.ler_identidade(end);
        // Fecha a transação mesmo se a leitura falhou.
        self.tentar(|b| b.escrever(end, REG_TRANSACAO, APLICAR))?;
        self.bus.pausa(10);
        let (nome, modelo) = lido?;
        if &nome != b"FURY" || !MODELOS.contains(&modelo) {
            let msg = format!("controlador desconhecido {nome:02X?}, modelo {modelo:02X}");
            return Err(erro(ErrorKind::Unsupported, msg));
        }
        Ok(())
    }

    fn ler_identidade(&mut self, end: u8) -> io::Result<([u8; 4], u8)> {
        let mut nome = [0; 4];
        for (reg, b) in (1..).zip(&mut nome) {
            *b = self.ler(end, reg)?;
            self.bus.pausa(10);
        }
        Ok((nome, self.ler(end, REG_MODELO)?))
    }

    /// Escreve em todos os pentes e espera uma vez só.
    fn todos(&mut self, reg: u8, valor: u8) -> io::Result<()> {
        for i in 0..self.pentes.len() {
            let end = self.pentes[i];
            self.tentar(|b| b.escrever(end, reg, valor))?;
        }
        self.bus.pausa(10);
        Ok(())
    }

    fn mudar(&mut self, reg: u8, valor: u8) -> io::Result<()> {
        if self.enviado[reg as usize] != Some(valor) {
            self.enviado[reg as usize] = None;
            self.todos(reg, valor)?;
            self.enviado[reg as usize] = Some(valor);
        }
        Ok(())
    }

    /// Envia só o que mudou desde o último envio desta conexão.
    pub fn mostrar(&mut self, luz: Luz) -> io::Result<()> {
        if self.enviado[REG_MODO as usize] != Some(MODO_DIRETO) {
            self.todos(REG_TRANSACAO, COMECAR)?;
            self.todos(REG_INDICE, 0)?;
            self.todos(REG_TRANSACAO, APLICAR)?;
        }
        self.todos(REG_TRANSACAO, COMECAR)?;
        let r = self.registros(luz);
        // Nunca deixa a transação aberta.
        self.todos(REG_TRANSACAO, APLICAR)?;
        r
    }

    fn registros(&mut self, luz: Luz) -> io::Result<()> {
        self.mudar(REG_MODO, MODO_DIRETO)?;
        if luz.ligada {
            let [r, g, b, _] = luz.cor.to_le_bytes();
            for led in 0..LEDS {
                let base = REG_CORES + 3 * led;
                self.mudar(base, r)?;
                self.mudar(base + 1, g)?;
                self.mudar(base + 2, b)?;
            }
        }
        self.mudar(REG_BRILHO, luz.nivel())?;
        self.mudar(REG_QTD_PENTES, self.pentes.len().min(4) as u8)
    }

    /// Lê de volta o modo e o brilho em cada pente.
    fn conferir(&mut self, luz: Luz) -> io::Result<()> {
        self.bus.pausa(50); // logo depois de aplicar, o controlador fica ocupado
        for i in 0..self.pentes.len() {
            let end = self.pentes[i];
            let modo = self.ler(end, REG_MODO)?;
            self.bus.pausa(10);
            let lido = (modo, self.ler(end, REG_BRILHO)?);
            self.bus.pausa(10);
            if lido != (MODO_DIRETO, luz.nivel()) {
                let msg = format!("pente 0x{end:02X} não aceitou: modo e brilho {lido:02X?}");
                return Err(erro(ErrorKind::Other, msg));
            }
        }
        Ok(())
    }
}

/// Envia tudo de novo, sem supor o estado atual da memória, e confere.
pub fn aplicar(luz: Luz) -> io::Result<()> {
    let mut r = Ram::abrir()?;
    r.mostrar(luz)?;
    r.conferir(luz)
}

#[cfg(test)]
mod testes {
    use super::*;

    const A: usize = 0x61;
    const B: usize = 0x63;

    struct Falso {
        regs: Vec<[u8; 256]>,
        escritas: Vec<(u8, u8, u8)>,
        falhas: u32,
        ocupado: u32,
    }

    impl Falso {
        fn novo() -> Self {
            let mut regs = vec![[0u8; 256]; 128];
            for i in [1, 3] {
                regs[0x50 + i][0] = 0x51;
                regs[0x60 + i][1..5].copy_from_slice(b"FURY");
                regs[0x60 + i][6] = 0x10;
            }
            Falso { regs, escritas: vec![], falhas: 0, ocupado: 0 }
        }
        fn responde(&mut self, end: u8) -> io::Result<()> {
            if self.falhas > 0 {
                self.falhas -= 1;
                return Err(erro(ErrorKind::Other, "falha simulada"));
            }
            match end {
                0x51 | 0x53 | 0x61 | 0x63 => Ok(()),
                _ => Err(erro(ErrorKind::Other, "ninguém")),
            }
        }
    }

    impl Barramento for Falso {
        fn ler_byte(&mut self, end: u8, reg: u8) -> io::Result<u8> {
            self.responde(end)?;
            Ok(self.regs[end as usize][reg as usize])
        }
        fn ler_word(&mut self, end: u8, reg: u8) -> io::Result<u16> {
            if self.ocupado > 0 {
                self.ocupado -= 1;
                return Ok(0xFFFF);
            }
            Ok((self.ler_byte(end, reg)? as u16) << 8)
        }
        fn escrever(&mut self, end: u8, reg: u8, valor: u8) -> io::Result<()> {
            self.responde(end)?;
            assert!(end >= LUZ, "nunca escreve no SPD");
            self.escritas.push((end, reg, valor));
            self.regs[end as usize][reg as usize] = valor;
            Ok(())
        }
        fn pausa(&mut self, _: u64) {}
    }

    const LUZ_A: Luz = Luz { ligada: true, cor: 0xEF_FF_7A, brilho: 40 };

    #[test]
    fn acende_os_dois_pentes() {
        let mut r = Ram::achar(Falso::novo()).unwrap();
        assert_eq!(r.pentes, [0x61, 0x63]);
        r.mostrar(LUZ_A).unwrap();
        r.conferir(LUZ_A).unwrap();
        for p in [A, B] {
            assert_eq!(r.bus.regs[p][0x50..0x53], [0x7A, 0xFF, 0xEF]);
            assert_eq!(r.bus.regs[p][0x71..0x74], [0x7A, 0xFF, 0xEF]);
            assert_eq!(r.bus.regs[p][REG_BRILHO as usize], 40);
            assert_eq!(r.bus.regs[p][REG_TRANSACAO as usize], APLICAR);
        }
    }

    #[test]
    fn acha_o_pente_com_o_spd_em_outra_pagina() {
        let mut f = Falso::novo();
        f.regs[0x51][0] = 0;
        f.regs[0x53][0] = 0xFF;
        assert_eq!(Ram::achar(f).unwrap().pentes, [0x61, 0x63]);
    }

    #[test]
    fn apagar_zera_o_brilho() {
        let mut r = Ram::achar(Falso::novo()).unwrap();
        let luz = Luz { ligada: false, ..LUZ_A };
        r.mostrar(luz).unwrap();
        r.conferir(luz).unwrap();
        assert_eq!(r.bus.regs[A][REG_BRILHO as usize], 0);
    }

    #[test]
    fn previa_so_envia_a_diferenca() {
        let mut r = Ram::achar(Falso::novo()).unwrap();
        r.mostrar(LUZ_A).unwrap();
        r.bus.escritas.clear();
        r.mostrar(Luz { brilho: 41, ..LUZ_A }).unwrap();
        // Começar, brilho e aplicar, em dois pentes.
        assert_eq!(r.bus.escritas.len(), 6);
    }

    #[test]
    fn insiste_quando_o_barramento_falha() {
        let mut r = Ram::achar(Falso::novo()).unwrap();
        r.bus.falhas = 3;
        r.mostrar(LUZ_A).unwrap();
        r.conferir(LUZ_A).unwrap();
    }

    #[test]
    fn repete_leitura_com_controlador_ocupado() {
        let mut r = Ram::achar(Falso::novo()).unwrap();
        r.mostrar(LUZ_A).unwrap();
        r.bus.ocupado = 4;
        r.conferir(LUZ_A).unwrap();
        r.bus.ocupado = 100;
        assert!(r.conferir(LUZ_A).is_err());
    }

    #[test]
    fn percebe_que_a_memoria_nao_aceitou() {
        let mut r = Ram::achar(Falso::novo()).unwrap();
        r.mostrar(LUZ_A).unwrap();
        r.bus.regs[B][REG_BRILHO as usize] = 7;
        assert!(r.conferir(LUZ_A).is_err());
    }

    #[test]
    fn ignora_controlador_desconhecido() {
        let mut f = Falso::novo();
        f.regs[A][1] = b'X';
        f.regs[B][1] = b'X';
        assert!(Ram::achar(f).is_err());
    }

    fn pente(fabricante: &str, tipo: u8) -> Vec<u8> {
        let mut v = vec![0u8; 0x28];
        v[0] = 17;
        v[1] = 0x28;
        v[0x0D] = 0x40;
        v[0x12] = tipo;
        v[0x17] = 2;
        v.extend(b"DIMM 1\0");
        v.extend(fabricante.as_bytes());
        v.extend([0, 0]);
        v
    }

    #[test]
    fn so_aceita_kingston_ddr5() {
        let k = pente("Kingston", 34);
        assert!(so_kingston_ddr5(&[k.clone(), k.clone()].concat()));
        assert!(!so_kingston_ddr5(&[k.clone(), pente("Corsair", 34)].concat()));
        assert!(!so_kingston_ddr5(&pente("Kingston", 26)));
        assert!(!so_kingston_ddr5(&[]));
        assert!(!so_kingston_ddr5(&k[..20]));
    }

    #[test]
    #[ignore = "lê a tabela SMBIOS deste PC"]
    fn memoria_deste_pc() {
        assert!(memoria_compativel());
    }
}
