//! Cliente mínimo do servidor SDK do OpenRGB, só para a memória RAM.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::thread::sleep;
use std::time::Duration;

const PORTA: u16 = 6742;
const PROTOCOLO: u32 = 4;
const TIPO_DRAM: u32 = 1;
const FLAG_BRILHO: u32 = 1 << 4;

const PKT_QTD_CONTROLADORES: u32 = 0;
const PKT_DADOS_CONTROLADOR: u32 = 1;
const PKT_VERSAO: u32 = 40;
const PKT_NOME_CLIENTE: u32 = 50;
const PKT_MUDAR_LEDS: u32 = 1050;
const PKT_MUDAR_MODO: u32 = 1101;

/// O que a luz da RAM deve mostrar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Luz {
    pub ligada: bool,
    /// 0x00BBGGRR: mesmo formato do OpenRGB e do Windows.
    pub cor: u32,
    /// 1 a 100.
    pub brilho: u32,
}

fn erro(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

struct Leitor<'a> {
    dados: &'a [u8],
    pos: usize,
}

impl<'a> Leitor<'a> {
    fn bytes(&mut self, n: usize) -> io::Result<&'a [u8]> {
        let fim = self.pos.checked_add(n).ok_or_else(|| erro("tamanho inválido"))?;
        let b = self.dados.get(self.pos..fim).ok_or_else(|| erro("resposta curta"))?;
        self.pos = fim;
        Ok(b)
    }
    fn u16(&mut self) -> io::Result<u16> {
        let b = self.bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> io::Result<u32> {
        let b = self.bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn texto(&mut self) -> io::Result<String> {
        let n = self.u16()? as usize;
        let b = self.bytes(n)?;
        Ok(String::from_utf8_lossy(b).trim_end_matches('\0').to_string())
    }
}

struct Modo {
    nome: String,
    flags: u32,
    bytes: Vec<u8>,
    pos_brilho: usize,
    brilho_min: u32,
    brilho_max: u32,
    brilho: u32,
}

struct Ram {
    dispositivo: u32,
    ativo: usize,
    modos: Vec<Modo>,
    cores: Vec<u32>,
}

impl Ram {
    /// "Direct" aceita qualquer cor por LED; sem ele não há como controlar.
    fn direto(&self) -> io::Result<usize> {
        self.modos
            .iter()
            .position(|m| m.nome == "Direct" && m.flags & FLAG_BRILHO != 0)
            .ok_or_else(|| erro("a RAM não tem modo Direct com brilho"))
    }
}

/// Lê a descrição de um controlador; `None` se não for RAM.
fn ler_ram(dispositivo: u32, dados: &[u8]) -> io::Result<Option<Ram>> {
    let mut l = Leitor { dados, pos: 0 };
    l.u32()?; // tamanho total
    if l.u32()? != TIPO_DRAM {
        return Ok(None);
    }
    for _ in 0..6 {
        l.texto()?; // nome, fabricante, descrição, versão, serial, local
    }
    let qtd_modos = l.u16()?;
    let ativo = l.u32()? as usize;

    let mut modos = Vec::new();
    for _ in 0..qtd_modos {
        let inicio = l.pos;
        let nome = l.texto()?;
        l.u32()?; // valor
        let flags = l.u32()?;
        l.bytes(8)?; // velocidade mín/máx
        let brilho_min = l.u32()?;
        let brilho_max = l.u32()?;
        l.bytes(12)?; // cores mín/máx, velocidade
        let pos_brilho = l.pos - inicio;
        let brilho = l.u32()?;
        l.bytes(8)?; // direção, modo de cor
        let n = l.u16()? as usize;
        l.bytes(n * 4)?;
        let bytes = dados[inicio..l.pos].to_vec();
        modos.push(Modo { nome, flags, bytes, pos_brilho, brilho_min, brilho_max, brilho });
    }

    for _ in 0..l.u16()? {
        l.texto()?; // zona
        l.bytes(16)?; // tipo, LEDs mín/máx/quantidade
        let matriz = l.u16()? as usize;
        l.bytes(matriz)?;
        for _ in 0..l.u16()? {
            l.texto()?; // segmento
            l.bytes(12)?;
        }
    }
    for _ in 0..l.u16()? {
        l.texto()?; // LED
        l.u32()?;
    }
    let mut cores = Vec::new();
    for _ in 0..l.u16()? {
        cores.push(l.u32()? & 0xFF_FFFF);
    }
    Ok(Some(Ram { dispositivo, ativo, modos, cores }))
}

struct Conexao(TcpStream);

impl Conexao {
    fn abrir() -> io::Result<Self> {
        let end = SocketAddr::from(([127, 0, 0, 1], PORTA));
        let s = TcpStream::connect_timeout(&end, Duration::from_secs(2))?;
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        s.set_write_timeout(Some(Duration::from_secs(5)))?;
        let mut c = Conexao(s);
        c.enviar(0, PKT_VERSAO, &PROTOCOLO.to_le_bytes())?;
        let v = c.receber(PKT_VERSAO)?;
        if (Leitor { dados: &v, pos: 0 }).u32()? < PROTOCOLO {
            return Err(erro("versão do OpenRGB antiga demais"));
        }
        c.enviar(0, PKT_NOME_CLIENTE, b"DIMMer\0")?;
        Ok(c)
    }

    fn enviar(&mut self, dispositivo: u32, id: u32, dados: &[u8]) -> io::Result<()> {
        let mut p = Vec::with_capacity(16 + dados.len());
        p.extend_from_slice(b"ORGB");
        p.extend_from_slice(&dispositivo.to_le_bytes());
        p.extend_from_slice(&id.to_le_bytes());
        p.extend_from_slice(&(dados.len() as u32).to_le_bytes());
        p.extend_from_slice(dados);
        self.0.write_all(&p)
    }

    /// Espera o pacote pedido, ignorando avisos que cheguem no meio.
    fn receber(&mut self, id: u32) -> io::Result<Vec<u8>> {
        for _ in 0..50 {
            let mut cab = [0u8; 16];
            self.0.read_exact(&mut cab)?;
            if &cab[..4] != b"ORGB" {
                return Err(erro("resposta não é do OpenRGB"));
            }
            let recebido = u32::from_le_bytes(cab[8..12].try_into().unwrap());
            let tam = u32::from_le_bytes(cab[12..16].try_into().unwrap()) as usize;
            if tam > 16 * 1024 * 1024 {
                return Err(erro("resposta grande demais"));
            }
            let mut dados = vec![0u8; tam];
            self.0.read_exact(&mut dados)?;
            if recebido == id {
                return Ok(dados);
            }
        }
        Err(erro("o OpenRGB não respondeu ao pedido"))
    }

    fn achar_rams(&mut self) -> io::Result<Vec<Ram>> {
        self.enviar(0, PKT_QTD_CONTROLADORES, &[])?;
        let r = self.receber(PKT_QTD_CONTROLADORES)?;
        let qtd = Leitor { dados: &r, pos: 0 }.u32()?;
        let mut rams = Vec::new();
        for i in 0..qtd {
            self.enviar(i, PKT_DADOS_CONTROLADOR, &PROTOCOLO.to_le_bytes())?;
            let d = self.receber(PKT_DADOS_CONTROLADOR)?;
            rams.extend(ler_ram(i, &d)?);
        }
        if rams.is_empty() {
            return Err(erro("RAM ainda não detectada"));
        }
        Ok(rams)
    }

    fn mudar_modo(&mut self, ram: &Ram, modo: usize, brilho: u32) -> io::Result<()> {
        let m = &ram.modos[modo];
        let mut dados = m.bytes.clone();
        dados[m.pos_brilho..m.pos_brilho + 4].copy_from_slice(&brilho.to_le_bytes());
        let mut p = Vec::with_capacity(8 + dados.len());
        p.extend_from_slice(&((8 + dados.len()) as u32).to_le_bytes());
        p.extend_from_slice(&(modo as u32).to_le_bytes());
        p.extend_from_slice(&dados);
        self.enviar(ram.dispositivo, PKT_MUDAR_MODO, &p)
    }

    fn mudar_cor(&mut self, ram: &Ram, cor: u32) -> io::Result<()> {
        let n = ram.cores.len();
        let mut p = Vec::with_capacity(6 + n * 4);
        p.extend_from_slice(&((6 + n * 4) as u32).to_le_bytes());
        p.extend_from_slice(&(n as u16).to_le_bytes());
        for _ in 0..n {
            p.extend_from_slice(&cor.to_le_bytes());
        }
        self.enviar(ram.dispositivo, PKT_MUDAR_LEDS, &p)
    }
}

fn brilho_alvo(m: &Modo, luz: Luz) -> u32 {
    let faixa = m.brilho_max.saturating_sub(m.brilho_min);
    if luz.ligada {
        m.brilho_min + (faixa * luz.brilho.min(100) / 100).max(1)
    } else {
        m.brilho_min
    }
}

/// Aplica a luz pedida e confere no OpenRGB se ela foi aceita.
///
/// Com `insistir`, passa por um brilho diferente antes do final, o que obriga o
/// OpenRGB a reenviar o comando mesmo quando ele acha que nada mudou.
pub fn aplicar(luz: Luz, insistir: bool) -> io::Result<()> {
    let mut c = Conexao::abrir()?;
    for r in &c.achar_rams()? {
        let modo = r.direto()?;
        let m = &r.modos[modo];
        let alvo = brilho_alvo(m, luz);
        let passo = (m.brilho_max.saturating_sub(m.brilho_min) / 10).max(1);
        let desvio = if alvo >= m.brilho_min + passo { alvo - passo } else { alvo + passo };
        let mut primeiro = Ok(());
        if insistir {
            primeiro = c.mudar_modo(r, modo, desvio);
            sleep(Duration::from_millis(300));
        }
        // Vai para o valor final mesmo que o primeiro envio tenha falhado.
        c.mudar_modo(r, modo, alvo)?;
        primeiro?;
        if luz.ligada {
            c.mudar_cor(r, luz.cor)?;
        }
    }
    sleep(Duration::from_millis(400));
    for r in &c.achar_rams()? {
        let modo = r.direto()?;
        if r.ativo != modo || r.modos[modo].brilho != brilho_alvo(&r.modos[modo], luz) {
            return Err(erro("o OpenRGB não aceitou o brilho"));
        }
        if luz.ligada && r.cores.iter().any(|&x| x != luz.cor) {
            return Err(erro("o OpenRGB não aceitou a cor"));
        }
    }
    Ok(())
}

/// Conexão mantida aberta enquanto a pessoa arrasta um controle.
pub struct Previa {
    conexao: Conexao,
    rams: Vec<Ram>,
    brilho: Option<u32>,
}

impl Previa {
    pub fn abrir() -> io::Result<Self> {
        let mut conexao = Conexao::abrir()?;
        let rams = conexao.achar_rams()?;
        Ok(Previa { conexao, rams, brilho: None })
    }

    pub fn mostrar(&mut self, luz: Luz) -> io::Result<()> {
        for r in &self.rams {
            let modo = r.direto()?;
            if self.brilho != Some(luz.brilho) {
                self.conexao.mudar_modo(r, modo, brilho_alvo(&r.modos[modo], luz))?;
            }
            self.conexao.mudar_cor(r, luz.cor)?;
        }
        self.brilho = Some(luz.brilho);
        Ok(())
    }
}
