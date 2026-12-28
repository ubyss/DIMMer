//! O painel: um pente de memória. A barra de luz no topo mostra a cor real,
//! os controles ficam no dissipador e os contatos fecham a base.

use crate::ram::Luz;
use crate::tela::*;

pub const LARGURA: f32 = 456.0;
pub const ALTURA: f32 = 298.0;
pub const MARGEM: f32 = 26.0;

const CHAVE: Caixa = caixa(392.0, 31.0, 44.0, 24.0);
const CAMPO: Caixa = caixa(20.0, 70.0, 256.0, 136.0);
const HEX: Caixa = caixa(292.0, 70.0, 144.0, 34.0);
const TRILHO: Caixa = caixa(84.0, 230.0, 296.0, 8.0);
const SAIR: Caixa = caixa(398.0, 254.0, 42.0, 22.0);

const TEXTO: Cor = hex(0xF1F1EF);
const TEXTO_2: Cor = hex(0xABADAF);
const GRAFITE: Cor = hex(0x202123);
const FUNDO: Cor = hex(0x131415);
const APAGADO: Cor = hex(0x3A3C3F);
const OURO: Cor = hex(0xC6A052);
const AVISO: Cor = hex(0xFFB45C);

/// Tons que LEDs mostram bem separados uns dos outros (0xRRGGBB).
pub const AMOSTRAS: [u32; 12] = [
    0xFFFFFF, 0xFFB46B, 0xFF0000, 0xFF5000, //
    0xFFC800, 0x9BFF00, 0x00FF00, 0x00FF96, //
    0x00FFFF, 0x0000FF, 0x8200FF, 0xFF0078,
];

pub fn amostra(i: usize) -> Caixa {
    let (c, l) = ((i % 4) as f32, (i / 4) as f32);
    caixa(292.0 + c * 38.0, 117.0 + l * 32.0, 30.0, 25.0)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alvo {
    Chave,
    Campo,
    Hex,
    Amostra(usize),
    Brilho,
    Sair,
}

/// 0x00BBGGRR (Windows) <-> 0xRRGGBB.
pub fn troca(c: u32) -> u32 {
    (c & 255) << 16 | c & 0xFF00 | c >> 16 & 255
}

/// Matiz (0 a 1) e pureza (0 = branco) para cor com LED no máximo.
fn de_hs(h: f32, s: f32) -> Cor {
    let k = |n: f32| {
        let t = (n + h * 6.0) % 6.0;
        1.0 - s * t.min(4.0 - t).clamp(0.0, 1.0)
    };
    [k(5.0) * 255.0, k(3.0) * 255.0, k(1.0) * 255.0]
}

fn para_hs(c: Cor) -> Option<(f32, f32)> {
    let [r, g, b] = c;
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    if d < 0.5 {
        return None;
    }
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    Some((h / 6.0, d / max))
}

pub struct Painel {
    pub luz: Luz,
    h: f32,
    s: f32,
    /// Quanto a barra está acesa agora (anima até o valor final).
    pub nivel: f32,
    pub foco: Option<Alvo>,
    /// O contorno de foco só aparece para quem usa o teclado.
    pub teclado: bool,
    pub sobre: Option<Alvo>,
    /// Texto em edição e se ele está todo selecionado.
    pub edicao: Option<(String, bool)>,
    /// Por que a última tentativa falhou.
    pub falhou: Option<&'static str>,
}

impl Painel {
    pub fn novo(luz: Luz) -> Self {
        let mut p = Painel {
            luz,
            h: 0.0,
            s: 0.0,
            nivel: 0.0,
            foco: None,
            teclado: false,
            sobre: None,
            edicao: None,
            falhou: None,
        };
        p.definir_cor(troca(luz.cor));
        p.luz = luz;
        p.nivel = p.nivel_final();
        p
    }

    pub fn nivel_final(&self) -> f32 {
        if self.luz.ligada {
            0.35 + 0.65 * self.luz.brilho as f32 / 100.0
        } else {
            0.0
        }
    }

    pub fn cor(&self) -> u32 {
        troca(self.luz.cor)
    }

    pub fn definir_cor(&mut self, rrggbb: u32) {
        self.luz.cor = troca(rrggbb);
        self.luz.ligada = true;
        match para_hs(hex(rrggbb)) {
            Some((h, s)) => (self.h, self.s) = (h, s),
            None => self.s = 0.0, // branco: guarda o matiz anterior
        }
    }

    pub fn mover_campo(&mut self, h: f32, s: f32) {
        self.h = h.clamp(0.0, 1.0);
        self.s = s.clamp(0.0, 1.0);
        let c = de_hs(self.h, self.s).map(|v| v.round() as u32);
        self.luz.cor = c[0] | c[1] << 8 | c[2] << 16;
        self.luz.ligada = true;
    }

    pub fn empurrar_campo(&mut self, dh: f32, ds: f32) {
        self.mover_campo(self.h + dh, self.s + ds);
    }

    pub fn mudar_brilho(&mut self, v: i32) {
        self.luz.brilho = v.clamp(1, 100) as u32;
        self.luz.ligada = true;
    }

    /// Leva o controle arrastado até o ponto do mouse.
    pub fn arrastar(&mut self, alvo: Alvo, x: f32, y: f32) {
        match alvo {
            Alvo::Campo => {
                self.mover_campo((x - CAMPO.x) / CAMPO.w, (y - CAMPO.y) / CAMPO.h);
            }
            Alvo::Brilho => {
                self.mudar_brilho(((x - TRILHO.x) / TRILHO.w * 100.0).round() as i32);
            }
            _ => {}
        }
    }

    pub fn achar(&self, x: f32, y: f32) -> Option<Alvo> {
        if let Some(i) = (0..AMOSTRAS.len()).find(|&i| amostra(i).contem(x, y, 3.0)) {
            return Some(Alvo::Amostra(i));
        }
        [
            (CHAVE.x - 74.0, CHAVE, Alvo::Chave, 5.0),
            (CAMPO.x, CAMPO, Alvo::Campo, 0.0),
            (HEX.x, HEX, Alvo::Hex, 0.0),
            (TRILHO.x, TRILHO, Alvo::Brilho, 10.0),
            (SAIR.x, SAIR, Alvo::Sair, 2.0),
        ]
        .into_iter()
        .find(|(x0, c, _, folga)| {
            // A chave também responde ao clique na palavra ao lado.
            caixa(*x0, c.y, c.x + c.w - x0, c.h).contem(x, y, *folga)
        })
        .map(|t| t.2)
    }

    /// Próximo controle na ordem do Tab.
    pub fn proximo_foco(&self, volta: bool) -> Alvo {
        let i = AMOSTRAS.iter().position(|&c| c == self.cor()).unwrap_or(0);
        let ordem =
            [Alvo::Chave, Alvo::Campo, Alvo::Hex, Alvo::Amostra(i), Alvo::Brilho, Alvo::Sair];
        let atual = self.foco.and_then(|f| {
            ordem.iter().position(|o| std::mem::discriminant(o) == std::mem::discriminant(&f))
        });
        let n = ordem.len();
        ordem[match (atual, volta) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(k), false) => (k + 1) % n,
            (Some(k), true) => (k + n - 1) % n,
        }]
    }

    pub fn desenhar(&self, escala: f32) -> Tela {
        let mut t = Tela::nova(LARGURA, ALTURA, MARGEM, escala);
        let cor = hex(self.cor());
        let forca = if self.luz.ligada { 1.0 } else { 0.5 };
        let corpo = caixa(0.0, 13.0, LARGURA, 271.0);

        t.sombra(caixa(4.0, 8.0, LARGURA - 8.0, ALTURA - 6.0), 8.0, 24.0, 0.42);

        // Placa e contatos, com o chanfro fora do centro como no DDR5.
        t.forma(caixa(8.0, 270.0, 224.0, 28.0), 2.0, FUNDO, 1.0);
        t.forma(caixa(242.0, 270.0, 206.0, 28.0), 2.0, FUNDO, 1.0);
        let mut x = 14.0;
        while x < 442.0 {
            if !(226.0..244.0).contains(&x) {
                t.forma(caixa(x, 286.0, 5.0, 10.0), 0.0, OURO, 1.0);
            }
            x += 8.0;
        }

        // Barra de luz: a mesma cor que está na memória.
        let acesa = mistura(APAGADO, cor, self.nivel);
        t.forma(caixa(6.0, 0.0, LARGURA - 12.0, 24.0), 5.0, acesa, 1.0);
        t.forma(corpo, 6.0, GRAFITE, 1.0);
        let nivel = self.nivel;
        t.degrade(caixa(0.0, 13.0, LARGURA, 44.0), 6.0, |_, v| {
            (cor, 0.20 * nivel * (1.0 - v) * (1.0 - v))
        });

        // Cabeçalho
        t.texto("DIMMer", 20.0, 43.0, 21.0, 700, TEXTO, Lado::Esquerda);
        let estado = if self.luz.ligada { "Acesa" } else { "Apagada" };
        t.texto(estado, 380.0, 43.0, 14.0, 400, TEXTO, Lado::Direita);
        let lig = self.luz.ligada;
        t.forma(CHAVE, 12.0, if lig { TEXTO } else { APAGADO }, 1.0);
        let bx = if lig { CHAVE.x + 23.0 } else { CHAVE.x + 3.0 };
        t.forma(caixa(bx, CHAVE.y + 3.0, 18.0, 18.0), 9.0, if lig { GRAFITE } else { TEXTO }, 1.0);

        // Campo: matiz na horizontal, do branco à cor pura na vertical.
        t.degrade(CAMPO, 5.0, |u, v| (de_hs(u.min(0.9999), v), forca));
        let (mx, my) = (CAMPO.x + self.h * CAMPO.w, CAMPO.y + self.s * CAMPO.h);
        let alca = caixa(mx - 10.0, my - 10.0, 20.0, 20.0);
        t.forma(alca.cresce(1.0), 11.0, FUNDO, 0.55);
        t.forma(alca, 10.0, hex(0xFFFFFF), 1.0);
        t.forma(alca.cresce(-3.0), 7.0, de_hs(self.h, self.s), 1.0);

        // Código da cor
        t.forma(HEX, 5.0, FUNDO, 1.0);
        if self.edicao.is_some() || self.sobre == Some(Alvo::Hex) {
            t.contorno(HEX, 5.0, 1.0, TEXTO_2, if self.edicao.is_some() { 1.0 } else { 0.5 });
        }
        t.forma(caixa(HEX.x + 8.0, HEX.y + 8.0, 18.0, 18.0), 3.0, cor, 1.0);
        let (valor, tudo) = match &self.edicao {
            Some((v, tudo)) => (v.clone(), *tudo),
            None => (format!("{:06X}", self.cor()), false),
        };
        let meio = HEX.y + HEX.h / 2.0;
        let xt = HEX.x + 36.0;
        t.texto("#", xt, meio, 16.0, 400, TEXTO_2, Lado::Esquerda);
        if tudo {
            t.forma(caixa(xt + 11.0, HEX.y + 7.0, 66.0, 20.0), 2.0, hex(0x4A5560), 1.0);
        }
        let w = t.texto(&valor, xt + 13.0, meio, 16.0, 400, TEXTO, Lado::Esquerda);
        if self.edicao.is_some() && !tudo {
            t.forma(caixa(xt + 14.0 + w, HEX.y + 8.0, 1.0, 18.0), 0.0, TEXTO, 1.0);
        }

        // Amostras
        for (i, &c) in AMOSTRAS.iter().enumerate() {
            let b = amostra(i);
            let atual = lig && c == self.cor();
            if atual {
                t.contorno(b.cresce(3.0), 7.0, 2.0, TEXTO, 1.0);
            } else if self.sobre == Some(Alvo::Amostra(i)) {
                t.contorno(b.cresce(3.0), 7.0, 1.0, TEXTO_2, 1.0);
            }
            t.forma(b, 4.0, hex(c), forca);
        }

        // Brilho
        let meio = TRILHO.y + TRILHO.h / 2.0;
        t.texto("Brilho", 20.0, meio, 14.0, 400, TEXTO, Lado::Esquerda);
        t.degrade(TRILHO, 4.0, |u, _| (mistura(FUNDO, cor, u), 1.0));
        t.contorno(TRILHO, 4.0, 1.0, APAGADO, 1.0);
        let bx = TRILHO.x + TRILHO.w * self.luz.brilho as f32 / 100.0;
        let alca = caixa(bx - 5.0, TRILHO.y - 8.0, 10.0, 24.0);
        t.forma(alca.cresce(2.0), 7.0, GRAFITE, 1.0);
        t.forma(alca, 5.0, if lig { TEXTO } else { TEXTO_2 }, 1.0);
        t.texto(&format!("{}%", self.luz.brilho), 436.0, meio, 14.0, 400, TEXTO, Lado::Direita);

        // Rodapé
        let (frase, c) = if let Some(aviso) = self.falhou {
            (aviso, AVISO)
        } else if lig {
            ("O PC vai ligar com esta cor.", TEXTO_2)
        } else {
            ("O PC vai ligar com a luz apagada.", TEXTO_2)
        };
        t.texto(frase, 20.0, 265.0, 13.0, 400, c, Lado::Esquerda);
        let c = if self.sobre == Some(Alvo::Sair) { TEXTO } else { TEXTO_2 };
        t.texto("Sair", 436.0, 265.0, 13.0, 400, c, Lado::Direita);

        if let (true, Some(f)) = (self.teclado, self.foco) {
            let (b, r) = match f {
                Alvo::Chave => (CHAVE.cresce(4.0), 16.0),
                Alvo::Campo => (CAMPO.cresce(4.0), 8.0),
                Alvo::Hex => (HEX.cresce(4.0), 8.0),
                Alvo::Amostra(i) => (amostra(i).cresce(5.0), 8.0),
                Alvo::Brilho => (TRILHO.cresce(12.0), 10.0),
                Alvo::Sair => (SAIR, 5.0),
            };
            t.contorno(b, r, 2.0, hex(0x7FB7FF), 1.0);
        }
        t
    }
}

/// Ícone quadrado de `n` pixels: a barra na cor atual sobre o pente, em uma cor
/// só. As medidas caem em pixels inteiros já no tamanho 16.
pub fn icone(n: i32, corpo: Cor, barra: Cor) -> Vec<u32> {
    let mut t = Tela::nova(16.0, 16.0, 0.0, n as f32 / 16.0);
    t.forma(caixa(0.0, 1.0, 16.0, 3.0), 1.0, barra, 1.0);
    t.forma(caixa(0.0, 5.0, 16.0, 7.0), 1.0, corpo, 1.0);
    for x in [2.0, 5.0, 9.0, 12.0] {
        t.recorte(caixa(x, 7.0, 2.0, 3.0), 0.0);
    }
    // Contatos: o vão maior, fora do centro, é o chanfro do encaixe.
    for x in [1.0, 3.0, 5.0, 8.0, 10.0, 12.0, 14.0] {
        t.forma(caixa(x, 12.0, 1.0, 2.0), 0.0, corpo, 1.0);
    }
    t.pixels()
}

#[cfg(test)]
mod testes {
    use super::*;

    fn bmp(w: i32, h: i32, px: &[u32], fundo: u32) -> Vec<u8> {
        let mut b = b"BM".to_vec();
        b.extend((54 + px.len() as u32 * 4).to_le_bytes());
        b.extend([0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0]);
        b.extend(w.to_le_bytes());
        b.extend((-h).to_le_bytes());
        b.extend([1, 0, 32, 0]);
        b.extend([0; 24]);
        for p in px {
            let a = p >> 24;
            for k in 0..3 {
                b.push(((p >> (8 * k) & 255) + (fundo >> (8 * k) & 255) * (255 - a) / 255).min(255) as u8);
            }
            b.push(255);
        }
        b
    }

    #[test]
    fn cores_vao_e_voltam() {
        for c in AMOSTRAS {
            let mut p = Painel::novo(Luz { ligada: true, cor: troca(c), brilho: 100 });
            assert_eq!(p.cor(), c);
            p.empurrar_campo(0.0, 0.0);
            for (a, b) in hex(p.cor()).into_iter().zip(hex(c)) {
                assert!((a - b).abs() <= 1.0, "{c:06X} virou {:06X}", p.cor());
            }
        }
    }

    #[test]
    fn cada_controle_responde_no_proprio_centro() {
        let p = Painel::novo(Luz { ligada: true, cor: 255, brilho: 50 });
        let meio = |c: Caixa| (c.x + c.w / 2.0, c.y + c.h / 2.0);
        for (c, a) in [
            (CHAVE, Alvo::Chave),
            (CAMPO, Alvo::Campo),
            (HEX, Alvo::Hex),
            (TRILHO, Alvo::Brilho),
            (SAIR, Alvo::Sair),
            (amostra(0), Alvo::Amostra(0)),
            (amostra(11), Alvo::Amostra(11)),
        ] {
            let (x, y) = meio(c);
            assert_eq!(p.achar(x, y), Some(a));
        }
    }

    /// Grava imagens de conferência e o ícone do executável:
    /// DIMMER_FOTOS=<pasta> cargo test fotos
    #[test]
    fn fotos() {
        let Ok(pasta) = std::env::var("DIMMER_FOTOS") else { return };
        let salva = |nome: &str, p: &Painel, e: f32, fundo: u32| {
            let t = p.desenhar(e);
            std::fs::write(format!("{pasta}/{nome}.bmp"), bmp(t.w, t.h, &t.pixels(), fundo)).unwrap();
        };
        let mut p = Painel::novo(Luz { ligada: true, cor: troca(0xFF5000), brilho: 80 });
        salva("acesa", &p, 1.0, 0x5B6B78);
        salva("acesa150", &p, 1.5, 0xE8EAEC);
        p.teclado = true;
        p.foco = Some(Alvo::Hex);
        p.edicao = Some(("FF5000".into(), true));
        p.falhou = Some("A memória não respondeu. Veja o dimmer.log.");
        salva("foco", &p, 1.0, 0x202020);
        let p = Painel::novo(Luz { ligada: false, cor: troca(0x00FF00), brilho: 100 });
        salva("apagada", &p, 1.0, 0x5B6B78);

        let tamanhos = [16, 20, 24, 32, 40, 48, 64, 128];
        let mut ico = vec![0, 0, 1, 0, tamanhos.len() as u8, 0];
        let mut dados: Vec<u8> = Vec::new();
        for n in tamanhos {
            let px = icone(n, hex(0xD5D8DB), hex(0xFF7A1A));
            let mascara = ((n + 31) / 32 * 4 * n) as usize;
            let tam = 40 + (n * n * 4) as usize + mascara;
            ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
            ico.extend((tam as u32).to_le_bytes());
            ico.extend(((6 + 16 * tamanhos.len() + dados.len()) as u32).to_le_bytes());
            dados.extend(40u32.to_le_bytes());
            dados.extend(n.to_le_bytes());
            dados.extend((2 * n).to_le_bytes());
            dados.extend([1, 0, 32, 0]);
            dados.extend([0; 24]);
            for y in (0..n).rev() {
                for x in 0..n {
                    let q = px[(y * n + x) as usize];
                    let a = q >> 24;
                    for k in 0..3 {
                        dados.push(if a == 0 { 0 } else { ((q >> (8 * k) & 255) * 255 / a).min(255) as u8 });
                    }
                    dados.push(a as u8);
                }
            }
            dados.extend(vec![0; mascara]);
            for (nome, corpo, barra, fundo) in [
                ("a", 0xD5D8DB, 0xFF7A1A, 0x202020),
                ("b", 0xE6E7E8, 0x00FF00, 0x202020),
                ("c", 0xE6E7E8, 0x77797C, 0x202020),
                ("d", 0x2A2C2F, 0x0060FF, 0xEEF1F4),
            ] {
                let px = icone(n, hex(corpo), hex(barra));
                std::fs::write(format!("{pasta}/icone_{nome}_{n}.bmp"), bmp(n, n, &px, fundo)).unwrap();
            }
        }
        ico.extend(dados);
        std::fs::write("res/dimmer.ico", ico).unwrap();
    }
}
