//! DIMMer: controla a luz da memória RAM por um painel na bandeja, falando
//! direto com ela pelo driver PawnIO. Ao iniciar (e ao voltar da suspensão)
//! reaplica a última escolha. Com `--startup` abre só na bandeja, sem painel.

#![windows_subsystem = "windows"] // sem janela de console

mod painel;
mod pawnio;
mod ram;
mod tela;

use painel::{icone, troca, Alvo, Painel, ALTURA, AMOSTRAS, LARGURA, MARGEM};
use ram::{Luz, Ram};
use std::cell::RefCell;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::os::windows::{ffi::OsStrExt, process::CommandExt};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};
use tela::hex;
use windows_sys::core::w;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::{CreateMutexW, CREATE_NO_WINDOW};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const MSG_BANDEJA: u32 = WM_APP + 1;
const MSG_ABRIR: u32 = WM_APP + 2;
const MSG_RESULTADO: u32 = WM_APP + 3;
const RELOGIO: usize = 1;
const FOCO: usize = 2;
const CF_UNICODETEXT: u32 = 13;

struct Pedido {
    luz: Luz,
    /// No início o driver pode demorar a subir: espera mais e repete.
    inicio: bool,
    /// Durante o arrasto: envia rápido, sem conferir.
    previa: bool,
}

struct App {
    painel: Painel,
    fila: Sender<Pedido>,
    msg_barra_criada: u32,
    icone: HICON,
    aberto: bool,
    fechou_em: Instant,
    abriu_em: Instant,
    /// 0 a 1: andamento da entrada do painel.
    entrada: f32,
    animar: bool,
    pos: POINT,
    escala: f32,
    arrasto: Option<Alvo>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Nada que envie mensagens de volta para a janela pode ser chamado aqui dentro.
fn com_app<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

fn arquivo(ext: &str) -> PathBuf {
    std::env::current_exe().unwrap_or_default().with_extension(ext)
}

// ---- configuração ----

fn carregar() -> Luz {
    let mut luz = Luz { ligada: false, cor: 0xFF_FFFF, brilho: 100 };
    for linha in fs::read_to_string(arquivo("cfg")).unwrap_or_default().lines() {
        match linha.split_once('=') {
            Some(("ligada", v)) => luz.ligada = v.trim() == "1",
            Some(("cor", v)) => {
                if let Ok(n) = u32::from_str_radix(v.trim(), 16) {
                    luz.cor = troca(n & 0xFF_FFFF);
                }
            }
            Some(("brilho", v)) => {
                if let Ok(n) = v.trim().parse::<u32>() {
                    luz.brilho = n.clamp(1, 100);
                }
            }
            _ => {}
        }
    }
    luz
}

fn salvar(luz: Luz) {
    let _ = fs::write(
        arquivo("cfg"),
        format!("ligada={}\ncor={:06X}\nbrilho={}\n", luz.ligada as u8, troca(luz.cor), luz.brilho),
    );
}

// ---- conversa com a memória, fora da interface ----

/// O índice viaja em MSG_RESULTADO, somado de 1; zero é sucesso.
const AVISOS: [&str; 4] = [
    "A memória não respondeu. Veja o dimmer.log.",
    "Falta o driver PawnIO. Instale por pawnio.eu.",
    "O DIMMer precisa rodar como administrador.",
    "Memória ou placa-mãe não compatível.",
];

fn aviso_de(e: &io::Error) -> usize {
    match e.kind() {
        ErrorKind::NotFound => 2,
        ErrorKind::PermissionDenied => 3,
        ErrorKind::Unsupported => 4,
        _ => 1,
    }
}

fn trabalhar(fila: Receiver<Pedido>, janela: usize) {
    let mut log = File::create(arquivo("log")).ok();
    let mut anotar = |t: String| {
        if let Some(f) = &mut log {
            let _ = writeln!(f, "{t}");
        }
    };
    let avisar = |aviso: usize| unsafe {
        PostMessageW(janela as HWND, MSG_RESULTADO, aviso, 0);
    };
    let origem = Instant::now();
    // Depois do primeiro sucesso, uma escolha da pessoa dispensa as repetições.
    let mut funcionou = false;
    while let Ok(mut p) = fila.recv() {
        let mut previa: Option<Ram<pawnio::Smbus>> = None;
        'pedido: loop {
            // Só interessa a escolha mais recente.
            while let Ok(mut novo) = fila.try_recv() {
                novo.inicio |= p.inicio;
                p = novo;
            }
            if p.previa && !p.inicio {
                if previa.is_none() {
                    previa = Ram::abrir().ok();
                }
                if previa.as_mut().is_some_and(|c| c.mostrar(p.luz).is_err()) {
                    previa = None;
                }
                thread::sleep(Duration::from_millis(40));
                match fila.recv_timeout(Duration::from_secs(2)) {
                    Ok(novo) => {
                        p = novo;
                        continue 'pedido;
                    }
                    Err(_) => break 'pedido,
                }
            }
            previa = None;

            let comeco = Instant::now();
            let passadas: &[u64] = if p.inicio { &[0, 10, 20] } else { &[0] };
            let limite = Duration::from_secs(if p.inicio { 180 } else { 12 });
            for &pausa in passadas {
                let mut espera = pausa;
                loop {
                    if let Ok(mut novo) = fila.recv_timeout(Duration::from_secs(espera)) {
                        novo.inicio |= p.inicio && !funcionou;
                        p = novo;
                        continue 'pedido;
                    }
                    let r = ram::aplicar(p.luz);
                    let s = origem.elapsed().as_secs();
                    let aviso = match r {
                        Ok(()) => {
                            anotar(format!("[{s}s] ok {:?}", p.luz));
                            avisar(0);
                            funcionou = true;
                            break;
                        }
                        Err(e) => {
                            anotar(format!("[{s}s] {e}"));
                            aviso_de(&e)
                        }
                    };
                    if comeco.elapsed() > limite {
                        avisar(aviso);
                        break 'pedido;
                    }
                    espera = 2;
                }
            }
            break;
        }
    }
}

fn enviar(inicio: bool, previa: bool) {
    com_app(|a| {
        let luz = a.painel.luz;
        if !previa && !inicio {
            salvar(luz);
        }
        let _ = a.fila.send(Pedido { luz, inicio, previa });
    });
}

// ---- bandeja ----

fn barra_clara() -> bool {
    let (mut v, mut tam) = (0u32, 4u32);
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut v as *mut u32).cast(),
            &mut tam,
        ) == 0
            && v == 1
    }
}

fn copiar(destino: &mut [u16], texto: &str) {
    let max = destino.len() - 1;
    for (d, c) in destino[..max].iter_mut().zip(texto.encode_utf16()) {
        *d = c;
    }
}

unsafe fn criar_icone(luz: Luz) -> HICON {
    let n = GetSystemMetrics(SM_CXSMICON).max(16);
    let corpo = hex(if barra_clara() { 0x2A2C2F } else { 0xE6E7E8 });
    let barra = hex(if luz.ligada { troca(luz.cor) } else { 0x77797C });
    let px = icone(n, corpo, barra);
    let mascara = vec![0u8; (n * n) as usize];
    let mut i: ICONINFO = std::mem::zeroed();
    i.fIcon = 1;
    i.hbmColor = CreateBitmap(n, n, 1, 32, px.as_ptr().cast());
    i.hbmMask = CreateBitmap(n, n, 1, 1, mascara.as_ptr().cast());
    let h = CreateIconIndirect(&i);
    DeleteObject(i.hbmColor);
    DeleteObject(i.hbmMask);
    h
}

unsafe fn bandeja(janela: HWND, acao: u32, aviso: &str) {
    let mut n: NOTIFYICONDATAW = std::mem::zeroed();
    n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = janela;
    n.uID = 1;
    if acao != NIM_DELETE {
        let Some(luz) = com_app(|a| a.painel.luz) else { return };
        let novo = criar_icone(luz);
        n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        n.uCallbackMessage = MSG_BANDEJA;
        n.hIcon = novo;
        let dica = if luz.ligada { "DIMMer: luz acesa" } else { "DIMMer: luz apagada" };
        copiar(&mut n.szTip, dica);
        if !aviso.is_empty() {
            n.uFlags |= NIF_INFO;
            n.dwInfoFlags = NIIF_WARNING;
            copiar(&mut n.szInfoTitle, "DIMMer");
            copiar(&mut n.szInfo, aviso);
        }
        Shell_NotifyIconW(acao, &n);
        if let Some(velho) = com_app(|a| std::mem::replace(&mut a.icone, novo)) {
            DestroyIcon(velho);
        }
    } else {
        Shell_NotifyIconW(acao, &n);
    }
}

// ---- painel ----

unsafe fn pintar(janela: HWND) {
    com_app(|a| {
        if !a.aberto {
            return;
        }
        let t = a.painel.desenhar(a.escala);
        let px = t.pixels();
        let mut bits = null_mut();
        let bmp = tela::criar_dib(t.w, t.h, &mut bits);
        if bmp.is_null() {
            return;
        }
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits.cast(), px.len());
        let dc = CreateCompatibleDC(null_mut());
        let antigo = SelectObject(dc, bmp);
        let suave = 1.0 - (1.0 - a.entrada).powi(3);
        let pos = POINT { x: a.pos.x, y: a.pos.y + ((1.0 - suave) * 10.0 * a.escala) as i32 };
        let tam = SIZE { cx: t.w, cy: t.h };
        let zero = POINT { x: 0, y: 0 };
        let mistura = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (suave * 255.0) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(janela, null_mut(), &pos, &tam, dc, &zero, 0, &mistura, ULW_ALPHA);
        SelectObject(dc, antigo);
        DeleteDC(dc);
        DeleteObject(bmp);
    });
}

unsafe fn abrir(janela: HWND) {
    // Fica centrado no ícone; se ele estiver escondido, vai para o canto.
    let mut id: NOTIFYICONIDENTIFIER = std::mem::zeroed();
    id.cbSize = std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32;
    id.hWnd = janela;
    id.uID = 1;
    let mut r: RECT = std::mem::zeroed();
    let achou = Shell_NotifyIconGetRect(&id, &mut r) == 0;
    let ponto = POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
    let monitor = MonitorFromPoint(ponto, MONITOR_DEFAULTTOPRIMARY);
    let mut m: MONITORINFO = std::mem::zeroed();
    m.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(monitor, &mut m);
    let (mut dx, mut dy) = (96, 96);
    GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    let escala = dx as f32 / 96.0;
    let px = |v: f32| (v * escala) as i32;
    let (w, h) = (px(LARGURA + 2.0 * MARGEM), px(ALTURA + 2.0 * MARGEM));
    let sobra = px(MARGEM - 12.0); // a sombra pode passar da área útil
    let a = m.rcWork;
    let centro = if achou { ponto.x } else { a.right };
    let x = (centro - w / 2).min(a.right - w + sobra).max(a.left - sobra);
    // Barra de tarefas no topo: abre para baixo.
    let y = if achou && ponto.y < a.top { a.top - sobra } else { a.bottom - h + sobra };

    let mut animacoes: BOOL = 1;
    SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut animacoes as *mut BOOL).cast(), 0);
    com_app(|p| {
        p.aberto = true;
        p.abriu_em = Instant::now();
        p.pos = POINT { x, y };
        p.escala = escala;
        p.animar = animacoes != 0;
        p.entrada = if p.animar { 0.0 } else { 1.0 };
        p.arrasto = None;
        p.painel.foco = None;
        p.painel.teclado = false;
        p.painel.sobre = None;
        p.painel.edicao = None;
        p.painel.nivel = p.painel.nivel_final();
    });
    pintar(janela);
    ShowWindow(janela, SW_SHOW);
    SetForegroundWindow(janela);
    SetTimer(janela, RELOGIO, 15, None);
}

unsafe fn fechar(janela: HWND) {
    let estava = com_app(|a| {
        a.fechou_em = Instant::now();
        std::mem::replace(&mut a.aberto, false)
    });
    if estava == Some(true) {
        ReleaseCapture();
        KillTimer(janela, RELOGIO);
        ShowWindow(janela, SW_HIDE);
    }
}

unsafe fn passo_animacao(janela: HWND) {
    let parou = com_app(|a| {
        let fim = a.painel.nivel_final();
        if !a.animar {
            a.painel.nivel = fim;
            return true;
        }
        a.entrada = (a.entrada + 0.11).min(1.0);
        a.painel.nivel += (fim - a.painel.nivel) * 0.22;
        if (fim - a.painel.nivel).abs() < 0.01 {
            a.painel.nivel = fim;
        }
        a.entrada >= 1.0 && a.painel.nivel == fim
    });
    pintar(janela);
    if parou != Some(false) {
        KillTimer(janela, RELOGIO);
    }
}

/// Depois de uma escolha concluída: grava, aplica e atualiza tudo na tela.
unsafe fn concluir(janela: HWND) {
    enviar(false, false);
    bandeja(janela, NIM_MODIFY, "");
    SetTimer(janela, RELOGIO, 15, None);
}

fn focar(alvo: Option<Alvo>, teclado: bool) {
    com_app(|a| {
        let p = &mut a.painel;
        p.foco = alvo;
        p.teclado = teclado;
        p.edicao = (alvo == Some(Alvo::Hex)).then(|| (format!("{:06X}", p.cor()), true));
    });
}

unsafe fn ativar(janela: HWND, alvo: Alvo) {
    match alvo {
        Alvo::Chave => {
            com_app(|a| a.painel.luz.ligada = !a.painel.luz.ligada);
            concluir(janela);
        }
        Alvo::Amostra(i) => {
            com_app(|a| a.painel.definir_cor(AMOSTRAS[i]));
            concluir(janela);
        }
        Alvo::Sair => {
            fechar(janela);
            DestroyWindow(janela);
        }
        _ => {}
    }
}

fn ponto(l: LPARAM) -> (f32, f32) {
    let e = com_app(|a| a.escala).unwrap_or(1.0);
    let (x, y) = ((l & 0xFFFF) as i16 as f32, (l >> 16 & 0xFFFF) as i16 as f32);
    (x / e - MARGEM, y / e - MARGEM)
}

unsafe fn mouse_desceu(janela: HWND, l: LPARAM) {
    let (x, y) = ponto(l);
    let alvo = com_app(|a| a.painel.achar(x, y)).flatten();
    focar(alvo, false);
    match alvo {
        Some(k @ (Alvo::Campo | Alvo::Brilho)) => {
            SetCapture(janela);
            com_app(|a| {
                a.arrasto = Some(k);
                a.painel.arrastar(k, x, y);
            });
            enviar(false, true);
            SetTimer(janela, RELOGIO, 15, None);
        }
        Some(k) => ativar(janela, k),
        None => {}
    }
    pintar(janela);
}

unsafe fn mouse_moveu(janela: HWND, l: LPARAM) {
    let (x, y) = ponto(l);
    let r = com_app(|a| {
        if let Some(k) = a.arrasto {
            let antes = a.painel.luz;
            a.painel.arrastar(k, x, y);
            a.painel.nivel = a.painel.nivel_final();
            return (antes != a.painel.luz, true);
        }
        let sobre = a.painel.achar(x, y);
        (std::mem::replace(&mut a.painel.sobre, sobre) != sobre, false)
    });
    if let Some((true, arrastando)) = r {
        if arrastando {
            enviar(false, true);
        }
        pintar(janela);
    }
}

unsafe fn tecla(janela: HWND, vk: u16) {
    let Some((foco, editando)) = com_app(|a| (a.painel.foco, a.painel.edicao.is_some())) else {
        return;
    };
    let shift = GetKeyState(VK_SHIFT as i32) < 0;
    let seta = match vk {
        VK_LEFT => Some((-1, 0)),
        VK_RIGHT => Some((1, 0)),
        VK_UP => Some((0, -1)),
        VK_DOWN => Some((0, 1)),
        _ => None,
    };
    match (vk, foco) {
        (VK_ESCAPE, _) if editando => focar(None, true),
        (VK_ESCAPE, _) => return fechar(janela),
        (VK_TAB, _) => {
            if let Some(k) = com_app(|a| a.painel.proximo_foco(shift)) {
                focar(Some(k), true);
            }
        }
        (VK_RETURN | VK_SPACE, Some(k)) if !editando => {
            com_app(|a| a.painel.teclado = true);
            return ativar(janela, k);
        }
        _ => {
            let (Some((dx, dy)), Some(k)) = (seta, foco) else { return };
            let mut mudou = true;
            com_app(|a| {
                a.painel.teclado = true;
                let passo = if shift { 10 } else { 1 };
                match k {
                    Alvo::Campo => a
                        .painel
                        .empurrar_campo((dx * passo) as f32 / 120.0, (dy * passo) as f32 / 50.0),
                    Alvo::Brilho => {
                        let b = a.painel.luz.brilho as i32;
                        a.painel.mudar_brilho(b + (dx - dy) * passo);
                    }
                    Alvo::Amostra(i) => {
                        let n = i as i32 + dx + dy * 4;
                        if (0..AMOSTRAS.len() as i32).contains(&n) {
                            a.painel.foco = Some(Alvo::Amostra(n as usize));
                            a.painel.definir_cor(AMOSTRAS[n as usize]);
                        }
                    }
                    _ => mudou = false,
                }
            });
            if mudou {
                concluir(janela);
            }
        }
    }
    pintar(janela);
}

unsafe fn ler_area(janela: HWND) -> String {
    let mut s = String::new();
    if OpenClipboard(janela) != 0 {
        let h = GetClipboardData(CF_UNICODETEXT);
        if !h.is_null() {
            let p = GlobalLock(h) as *const u16;
            if !p.is_null() {
                let max = GlobalSize(h) / 2;
                let t = std::slice::from_raw_parts(p, max.min(64));
                s = String::from_utf16_lossy(t.split(|&c| c == 0).next().unwrap_or(&[]));
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
    }
    s
}

unsafe fn escrever_area(janela: HWND, texto: &str) {
    let t: Vec<u16> = texto.encode_utf16().chain([0]).collect();
    if OpenClipboard(janela) != 0 {
        EmptyClipboard();
        let h = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2);
        if !h.is_null() {
            std::ptr::copy_nonoverlapping(t.as_ptr(), GlobalLock(h).cast(), t.len());
            GlobalUnlock(h);
            if SetClipboardData(CF_UNICODETEXT, h).is_null() {
                GlobalFree(h);
            }
        }
        CloseClipboard();
    }
}

/// Digitação no campo do código da cor. Aplica quando completa 6 dígitos.
unsafe fn letra(janela: HWND, c: u32) {
    let colado = if c == 0x16 { ler_area(janela) } else { String::new() };
    if c == 0x03 {
        if let Some(Some(cor)) = com_app(|a| a.painel.edicao.as_ref().map(|_| a.painel.cor())) {
            escrever_area(janela, &format!("#{cor:06X}"));
        }
        return;
    }
    let aplicou = com_app(|a| {
        let Some((v, tudo)) = &mut a.painel.edicao else { return false };
        let novos: String = match c {
            1 => {
                *tudo = true;
                return false;
            }
            8 => {
                if std::mem::take(tudo) {
                    v.clear();
                }
                v.pop();
                return false;
            }
            0x16 => colado.chars().filter(char::is_ascii_hexdigit).collect(),
            _ => char::from_u32(c).filter(char::is_ascii_hexdigit).into_iter().collect(),
        };
        if novos.is_empty() {
            return false;
        }
        if std::mem::take(tudo) || c == 0x16 {
            v.clear();
        }
        v.extend(novos.to_ascii_uppercase().chars());
        v.truncate(6);
        match (v.len(), u32::from_str_radix(v, 16)) {
            (6, Ok(cor)) => {
                a.painel.definir_cor(cor);
                true
            }
            _ => false,
        }
    });
    if aplicou == Some(true) {
        concluir(janela);
    }
    pintar(janela);
}

unsafe extern "system" fn janela_proc(j: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        MSG_BANDEJA => {
            if matches!(l as u32, WM_LBUTTONUP | WM_RBUTTONUP) {
                // O clique que tira o foco já fechou o painel: não reabrir.
                let recente = com_app(|a| a.aberto || a.fechou_em.elapsed().as_millis() < 300);
                if recente == Some(false) {
                    abrir(j);
                } else {
                    fechar(j);
                }
            }
        }
        MSG_ABRIR => abrir(j),
        MSG_RESULTADO => {
            let falhou = AVISOS.get(w.wrapping_sub(1)).copied();
            let aberto = com_app(|a| {
                a.painel.falhou = falhou;
                a.aberto
            });
            if let (Some(aviso), Some(false)) = (falhou, aberto) {
                bandeja(j, NIM_MODIFY, aviso);
            }
            pintar(j);
        }
        WM_TIMER if w == FOCO => {
            KillTimer(j, FOCO);
            if com_app(|a| a.aberto) == Some(true) {
                SetForegroundWindow(j);
            }
        }
        WM_TIMER => passo_animacao(j),
        WM_ACTIVATE if w & 0xFFFF == 0 => {
            // Logo ao abrir, quem lançou o app pode puxar o foco de volta:
            // nesse caso o painel continua e pede o foco outra vez.
            if com_app(|a| a.abriu_em.elapsed().as_millis() < 500) == Some(true) {
                SetTimer(j, FOCO, 250, None);
            } else {
                fechar(j);
            }
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => mouse_desceu(j, l),
        WM_MOUSEMOVE => mouse_moveu(j, l),
        WM_LBUTTONUP => {
            ReleaseCapture();
        }
        WM_CAPTURECHANGED => {
            if com_app(|a| a.arrasto.take().is_some()) == Some(true) {
                concluir(j);
            }
        }
        WM_MOUSEWHEEL => {
            let passos = (w >> 16) as i16 as i32 / 24; // um clique da roda = 5%
            com_app(|a| {
                let b = a.painel.luz.brilho as i32;
                a.painel.mudar_brilho(b + passos);
            });
            concluir(j);
            pintar(j);
        }
        WM_CLOSE => fechar(j), // Alt+F4 esconde; para encerrar existe o Sair
        WM_KEYDOWN => tecla(j, w as u16),
        WM_CHAR => letra(j, w as u32),
        WM_SETCURSOR => {
            let sobre = com_app(|a| a.painel.sobre).flatten();
            let c = match sobre {
                Some(Alvo::Hex) => IDC_IBEAM,
                Some(Alvo::Campo) => IDC_CROSS,
                Some(_) => IDC_HAND,
                None => IDC_ARROW,
            };
            SetCursor(LoadCursorW(null_mut(), c));
            return 1;
        }
        WM_POWERBROADCAST => {
            if w as u32 == PBT_APMRESUMEAUTOMATIC {
                enviar(true, false);
            }
            return 1;
        }
        WM_SETTINGCHANGE => bandeja(j, NIM_MODIFY, ""), // tema claro/escuro
        WM_DESTROY => {
            bandeja(j, NIM_DELETE, "");
            PostQuitMessage(0);
        }
        _ => {
            // O Explorer reiniciou: o ícone precisa ser recolocado.
            if com_app(|a| a.msg_barra_criada) == Some(msg) {
                bandeja(j, NIM_ADD, "");
                return 0;
            }
            return DefWindowProcW(j, msg, w, l);
        }
    }
    0
}

const CLASSE: *const u16 = w!("DimmerPainel");

/// Pede à cópia que já está rodando para abrir o painel.
unsafe fn abrir_existente() -> bool {
    let outra = FindWindowW(CLASSE, null());
    if outra.is_null() {
        return false;
    }
    AllowSetForegroundWindow(ASFW_ANY);
    PostMessageW(outra, MSG_ABRIR, 0, 0) != 0
}

/// Só administradores falam com o driver. A tarefa criada pelo instalador já
/// abre o app elevado, sem perguntar; sem ela, o Windows pede a permissão.
unsafe fn abrir_elevado(na_bandeja: bool) {
    let mut sistema = [0u16; 260];
    let n = GetSystemDirectoryW(sistema.as_mut_ptr(), 260) as usize;
    let schtasks = PathBuf::from(String::from_utf16_lossy(&sistema[..n])).join("schtasks.exe");
    let iniciou = std::process::Command::new(schtasks)
        .args(["/run", "/tn", "DIMMer"])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success());
    if iniciou {
        for _ in 0..50 {
            thread::sleep(Duration::from_millis(100));
            if !FindWindowW(CLASSE, null()).is_null() {
                if !na_bandeja {
                    abrir_existente();
                }
                return;
            }
        }
    }
    let exe: Vec<u16> =
        std::env::current_exe().unwrap_or_default().as_os_str().encode_wide().chain([0]).collect();
    let args = if na_bandeja { w!("--startup") } else { null() };
    ShellExecuteW(null_mut(), w!("runas"), exe.as_ptr(), args, null(), SW_SHOWNORMAL);
}

fn main() {
    unsafe {
        let na_bandeja = std::env::args().any(|a| a == "--startup");
        if IsUserAnAdmin() == 0 {
            if !abrir_existente() {
                abrir_elevado(na_bandeja);
            }
            return;
        }
        let classe = CLASSE;
        CreateMutexW(null(), 0, w!("Local\\DimmerUnico"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Já está rodando: abre o painel da que existe.
            abrir_existente();
            return;
        }

        let inst = GetModuleHandleW(null());
        let mut c: WNDCLASSW = std::mem::zeroed();
        c.lpfnWndProc = Some(janela_proc);
        c.hInstance = inst;
        c.lpszClassName = classe;
        c.hIcon = LoadIconW(inst, 1 as *const u16);
        RegisterClassW(&c);
        let j = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            classe,
            w!("DIMMer"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if j.is_null() {
            std::process::exit(1);
        }

        // A janela é elevada: sem isto, o Windows barra os avisos do Explorer
        // e o pedido de abrir vindo do atalho.
        let barra_criada = RegisterWindowMessageW(w!("TaskbarCreated"));
        for msg in [MSG_BANDEJA, MSG_ABRIR, barra_criada] {
            ChangeWindowMessageFilterEx(j, msg, MSGFLT_ALLOW, null_mut());
        }

        let (fila, recebe) = channel();
        let alvo = j as usize;
        thread::spawn(move || trabalhar(recebe, alvo));
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                painel: Painel::novo(carregar()),
                fila,
                msg_barra_criada: barra_criada,
                icone: null_mut(),
                aberto: false,
                fechou_em: Instant::now() - Duration::from_secs(1),
                abriu_em: Instant::now(),
                entrada: 1.0,
                animar: true,
                pos: POINT { x: 0, y: 0 },
                escala: 1.0,
                arrasto: None,
            })
        });
        bandeja(j, NIM_ADD, "");
        enviar(true, false);
        if !na_bandeja {
            abrir(j);
        }

        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
