//! Desenho por software: formas com borda suave e texto, em BGRA com alfa.

use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;

pub type Cor = [f32; 3];

pub const fn hex(c: u32) -> Cor {
    [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]
}

pub fn mistura(a: Cor, b: Cor, t: f32) -> Cor {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

#[derive(Clone, Copy)]
pub enum Lado {
    Esquerda,
    Direita,
}

#[derive(Clone, Copy)]
pub struct Caixa {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn caixa(x: f32, y: f32, w: f32, h: f32) -> Caixa {
    Caixa { x, y, w, h }
}

impl Caixa {
    pub fn contem(&self, x: f32, y: f32, folga: f32) -> bool {
        x >= self.x - folga
            && x < self.x + self.w + folga
            && y >= self.y - folga
            && y < self.y + self.h + folga
    }
    pub fn cresce(&self, d: f32) -> Caixa {
        caixa(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
}

/// Coordenadas lógicas; `escala` leva para pixels e `margem` desloca a origem.
pub struct Tela {
    pub w: i32,
    pub h: i32,
    escala: f32,
    margem: f32,
    px: Vec<[f32; 4]>,
}

fn distancia(px: f32, py: f32, c: Caixa, r: f32) -> f32 {
    let qx = (px - c.x - c.w / 2.0).abs() - c.w / 2.0 + r;
    let qy = (py - c.y - c.h / 2.0).abs() - c.h / 2.0 + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

impl Tela {
    pub fn nova(largura: f32, altura: f32, margem: f32, escala: f32) -> Self {
        let w = ((largura + 2.0 * margem) * escala).round() as i32;
        let h = ((altura + 2.0 * margem) * escala).round() as i32;
        Tela { w, h, escala, margem, px: vec![[0.0; 4]; (w * h) as usize] }
    }

    fn em_px(&self, c: Caixa) -> Caixa {
        let f = |v: f32| ((v + self.margem) * self.escala).round();
        let (x, y) = (f(c.x), f(c.y));
        caixa(x, y, f(c.x + c.w) - x, f(c.y + c.h) - y)
    }

    fn por(&mut self, i: usize, c: Cor, a: f32) {
        let p = &mut self.px[i];
        for k in 0..3 {
            p[k] = c[k] * a + p[k] * (1.0 - a);
        }
        p[3] = a + p[3] * (1.0 - a);
    }

    /// Visita os pixels de `c` com folga; passa a distância até a borda.
    fn visitar(&mut self, c: Caixa, r: f32, folga: f32, f: impl Fn(f32, f32, f32) -> (Cor, f32)) {
        let c = self.em_px(c);
        let r = (r * self.escala).min(c.w / 2.0).min(c.h / 2.0);
        let folga = folga * self.escala + 1.0;
        let (x0, x1) = ((c.x - folga).max(0.0) as i32, ((c.x + c.w + folga) as i32).min(self.w));
        let (y0, y1) = ((c.y - folga).max(0.0) as i32, ((c.y + c.h + folga) as i32).min(self.h));
        for y in y0..y1 {
            for x in x0..x1 {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let d = distancia(fx, fy, c, r);
                let (u, v) = ((fx - c.x) / c.w, (fy - c.y) / c.h);
                let (cor, a) = f(d / self.escala, u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
                if a > 0.0 {
                    self.por((y * self.w + x) as usize, cor, a.min(1.0));
                }
            }
        }
    }

    pub fn forma(&mut self, c: Caixa, r: f32, cor: Cor, a: f32) {
        self.degrade(c, r, |_, _| (cor, a));
    }

    /// `f` recebe a posição de 0 a 1 dentro da forma.
    pub fn degrade(&mut self, c: Caixa, r: f32, f: impl Fn(f32, f32) -> (Cor, f32)) {
        let s = self.escala;
        self.visitar(c, r, 0.0, |d, u, v| {
            let (cor, a) = f(u, v);
            (cor, a * (0.5 - d * s).clamp(0.0, 1.0))
        });
    }

    /// Abre um furo transparente.
    pub fn recorte(&mut self, c: Caixa, r: f32) {
        let c = self.em_px(c);
        let r = r * self.escala;
        for y in c.y as i32..(c.y + c.h) as i32 {
            for x in c.x as i32..(c.x + c.w) as i32 {
                let d = distancia(x as f32 + 0.5, y as f32 + 0.5, c, r);
                let fica = 1.0 - (0.5 - d).clamp(0.0, 1.0);
                self.px[(y * self.w + x) as usize].iter_mut().for_each(|v| *v *= fica);
            }
        }
    }

    pub fn contorno(&mut self, c: Caixa, r: f32, espessura: f32, cor: Cor, a: f32) {
        let s = self.escala;
        self.visitar(c, r, 0.0, |d, _, _| {
            let fora = (0.5 - d * s).clamp(0.0, 1.0);
            let dentro = (0.5 - (d + espessura) * s).clamp(0.0, 1.0);
            (cor, a * (fora - dentro))
        });
    }

    pub fn sombra(&mut self, c: Caixa, r: f32, alcance: f32, a: f32) {
        self.visitar(c, r, alcance, |d, _, _| {
            let t = (1.0 - d.max(0.0) / alcance).clamp(0.0, 1.0);
            ([0.0; 3], a * t * t * t)
        });
    }

    /// Texto centrado na altura `y`. Devolve a largura lógica.
    pub fn texto(&mut self, t: &str, x: f32, y: f32, tam: f32, peso: i32, cor: Cor, lado: Lado) -> f32 {
        let t: Vec<u16> = t.encode_utf16().collect();
        let face: Vec<u16> = "Bahnschrift\0".encode_utf16().collect();
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let fonte = CreateFontW(
                -((tam * self.escala).round() as i32),
                0,
                0,
                0,
                peso,
                0,
                0,
                0,
                DEFAULT_CHARSET as _,
                OUT_TT_PRECIS as _,
                CLIP_DEFAULT_PRECIS as _,
                ANTIALIASED_QUALITY as _,
                0,
                face.as_ptr(),
            );
            let fonte_antiga = SelectObject(dc, fonte);
            let mut m: SIZE = std::mem::zeroed();
            GetTextExtentPoint32W(dc, t.as_ptr(), t.len() as i32, &mut m);
            let (w, h) = (m.cx + 4, m.cy);
            let mut bits = null_mut();
            let bmp = criar_dib(w, h, &mut bits);
            if !bmp.is_null() {
                let bmp_antigo = SelectObject(dc, bmp);
                SetTextColor(dc, 0xFF_FFFF);
                SetBkColor(dc, 0);
                let r = RECT { left: 0, top: 0, right: w, bottom: h };
                ExtTextOutW(dc, 2, 0, ETO_OPAQUE, &r, t.as_ptr(), t.len() as u32, null());
                GdiFlush();
                let px = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
                let x0 = ((x + self.margem) * self.escala).round() as i32
                    - match lado {
                        Lado::Esquerda => 2,
                        Lado::Direita => m.cx + 2,
                    };
                let y0 = ((y + self.margem) * self.escala - h as f32 / 2.0).round() as i32;
                for j in 0..h {
                    for i in 0..w {
                        let a = (px[(j * w + i) as usize] >> 8 & 255) as f32 / 255.0;
                        let (dx, dy) = (x0 + i, y0 + j);
                        if a > 0.0 && dx >= 0 && dy >= 0 && dx < self.w && dy < self.h {
                            self.por((dy * self.w + dx) as usize, cor, a);
                        }
                    }
                }
                SelectObject(dc, bmp_antigo);
                DeleteObject(bmp);
            }
            SelectObject(dc, fonte_antiga);
            DeleteObject(fonte);
            DeleteDC(dc);
            m.cx as f32 / self.escala
        }
    }

    /// BGRA com alfa pré-multiplicado, como o Windows espera.
    pub fn pixels(&self) -> Vec<u32> {
        let b = |v: f32| (v + 0.5).clamp(0.0, 255.0) as u32;
        self.px.iter().map(|p| b(p[3] * 255.0) << 24 | b(p[0]) << 16 | b(p[1]) << 8 | b(p[2])).collect()
    }
}

pub unsafe fn criar_dib(w: i32, h: i32, bits: &mut *mut core::ffi::c_void) -> HBITMAP {
    let mut i: BITMAPINFO = std::mem::zeroed();
    i.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    i.bmiHeader.biWidth = w;
    i.bmiHeader.biHeight = -h;
    i.bmiHeader.biPlanes = 1;
    i.bmiHeader.biBitCount = 32;
    CreateDIBSection(null_mut(), &i, DIB_RGB_COLORS, bits, null_mut(), 0)
}
