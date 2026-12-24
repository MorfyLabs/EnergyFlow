//! Janelas transparentes (mascote solto e avisos), desenhadas pixel a pixel, e ícones.

use std::ptr::null_mut;

use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject,
    GetDC, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC,
    HGDIOBJ};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, UpdateLayeredWindow, HICON, ICONINFO,
    ULW_ALPHA};

pub fn cabecalho(largura: i32, altura: i32) -> BITMAPINFO {
    let mut i: BITMAPINFO = unsafe { std::mem::zeroed() };
    i.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    i.bmiHeader.biWidth = largura;
    i.bmiHeader.biHeight = -altura; // de cima para baixo
    i.bmiHeader.biPlanes = 1;
    i.bmiHeader.biBitCount = 32;
    i
}

unsafe fn dib(dc: HDC, l: i32, a: i32) -> Option<(HBITMAP, *mut u8)> {
    let info = cabecalho(l, a);
    let mut bits = null_mut();
    let b = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    (!b.is_null() && !bits.is_null()).then_some((b, bits as *mut u8))
}

/// A memória de uma janela transparente, reaproveitada entre os quadros.
pub struct Camada {
    dc: HDC,
    bitmap: HBITMAP,
    antigo: HGDIOBJ,
    bits: *mut u8,
    largura: i32,
    altura: i32,
}

impl Camada {
    pub fn nova(largura: i32, altura: i32) -> Option<Camada> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let Some((bitmap, bits)) = dib(dc, largura, altura) else {
                DeleteDC(dc);
                return None;
            };
            let antigo = SelectObject(dc, bitmap);
            Some(Camada { dc, bitmap, antigo, bits, largura, altura })
        }
    }

    pub fn serve(&self, largura: i32, altura: i32) -> bool {
        (self.largura, self.altura) == (largura, altura)
    }

    /// Mostra a imagem na janela, na posição (x, y) da tela, com a opacidade dada.
    pub fn mostrar(&mut self, janela: HWND, imagem: &Pixmap, x: i32, y: i32, opacidade: f32) {
        debug_assert!(self.serve(imagem.width() as i32, imagem.height() as i32));
        let bits = unsafe { std::slice::from_raw_parts_mut(self.bits, (self.largura * self.altura * 4) as usize) };
        for (d, o) in bits.chunks_exact_mut(4).zip(imagem.data().chunks_exact(4)) {
            d.copy_from_slice(&[o[2], o[1], o[0], o[3]]); // o Windows quer azul, verde, vermelho
        }
        let destino = POINT { x, y };
        let origem = POINT { x: 0, y: 0 };
        let tamanho = SIZE { cx: self.largura, cy: self.altura };
        let mistura = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0,
            SourceConstantAlpha: (opacidade.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: 1 };
        unsafe {
            UpdateLayeredWindow(janela, null_mut(), &destino, &tamanho, self.dc, &origem, 0, &mistura, ULW_ALPHA);
        }
    }
}

impl Drop for Camada {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.antigo);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// Um ícone do Windows a partir de um desenho quadrado.
pub fn icone(imagem: &Pixmap) -> HICON {
    let (l, a) = (imagem.width() as i32, imagem.height() as i32);
    unsafe {
        let tela = GetDC(null_mut());
        let cor = dib(tela, l, a);
        ReleaseDC(null_mut(), tela);
        let Some((cor, bits)) = cor else { return null_mut() };
        let bits = std::slice::from_raw_parts_mut(bits, (l * a * 4) as usize);
        for (d, o) in bits.chunks_exact_mut(4).zip(imagem.pixels()) {
            let c = o.demultiply();
            d.copy_from_slice(&[c.blue(), c.green(), c.red(), c.alpha()]);
        }
        let zeros = vec![0u8; (((l + 15) / 16) * 2 * a) as usize];
        let mascara = CreateBitmap(l, a, 1, 1, zeros.as_ptr().cast());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mascara, hbmColor: cor };
        let icone = CreateIconIndirect(&info);
        DeleteObject(cor);
        DeleteObject(mascara);
        icone
    }
}
