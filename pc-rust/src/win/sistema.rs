//! Chamadas soltas do Windows: registro, área de transferência, diálogos, monitores, rede.

use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{GlobalFree, BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR,
    MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows_sys::Win32::NetworkManagement::IpHelper::{GetIpAddrTable, MIB_IPADDRTABLE};
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard,
    SetClipboardData};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER,
    REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Controls::{InitCommonControlsEx, ICC_WIN95_CLASSES, INITCOMMONCONTROLSEX,
    TTF_IDISHWND, TTF_SUBCLASS, TTM_ADDTOOLW, TTM_SETMAXTIPWIDTH, TTS_ALWAYSTIP, TTS_NOPREFIX, TTTOOLINFOW};
use windows_sys::Win32::UI::Controls::Dialogs::{GetSaveFileNameW, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
    OPENFILENAMEW};
use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, SendMessageW, WS_EX_TOPMOST, WS_POPUP,
    GetClassNameW, GetForegroundWindow, GetWindowLongW,
    GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetWindowPos, GWL_STYLE, HWND_BOTTOM,
    HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNORMAL, WS_CAPTION};

use energyflow::nucleo::passeio::{Area, Janela, AREA_DE_TRABALHO};

const CHAVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn w(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain([0]).collect()
}

/// Copia o texto para um campo de tamanho fixo, terminado em zero.
pub fn copiar_em(destino: &mut [u16], texto: &str) {
    let max = destino.len() - 1;
    let mut n = 0;
    for u in texto.encode_utf16().take(max) {
        destino[n] = u;
        n += 1;
    }
    destino[n] = 0;
}

pub fn inicia_com_o_windows() -> bool {
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, w(CHAVE).as_ptr(), w("EnergyFlow").as_ptr(), RRF_RT_REG_SZ, null_mut(),
            null_mut(), null_mut()) == 0
    }
}

pub fn iniciar_com_o_windows(ligado: bool) {
    unsafe {
        if ligado {
            let Ok(exe) = std::env::current_exe() else { return };
            let comando = w(&format!("\"{}\" --bandeja", exe.display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, w(CHAVE).as_ptr(), w("EnergyFlow").as_ptr(), REG_SZ,
                comando.as_ptr().cast(), (comando.len() * 2) as u32);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, w(CHAVE).as_ptr(), w("EnergyFlow").as_ptr());
        }
    }
}

/// O tema dos aplicativos escolhido no Windows.
pub fn windows_claro() -> bool {
    let mut valor = 0u32;
    let mut tamanho = 4u32;
    let ok = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, w(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            w("AppsUseLightTheme").as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&mut valor as *mut u32).cast(),
            &mut tamanho) == 0
    };
    ok && valor != 0
}

pub fn ler_area_de_transferencia(janela: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(janela) == 0 {
            return None;
        }
        let mut texto = None;
        let dados = GetClipboardData(13); // CF_UNICODETEXT
        if !dados.is_null() {
            let p = GlobalLock(dados) as *const u16;
            if !p.is_null() {
                let max = GlobalSize(dados) / 2;
                let v = std::slice::from_raw_parts(p, max);
                let fim = v.iter().position(|&c| c == 0).unwrap_or(max);
                texto = Some(String::from_utf16_lossy(&v[..fim]));
                GlobalUnlock(dados);
            }
        }
        CloseClipboard();
        texto
    }
}

pub fn gravar_area_de_transferencia(janela: HWND, texto: &str) {
    let v = w(texto);
    unsafe {
        if OpenClipboard(janela) == 0 {
            return;
        }
        EmptyClipboard();
        let bloco = GlobalAlloc(GMEM_MOVEABLE, v.len() * 2);
        if !bloco.is_null() {
            let p = GlobalLock(bloco) as *mut u16;
            if !p.is_null() {
                p.copy_from_nonoverlapping(v.as_ptr(), v.len());
                GlobalUnlock(bloco);
            }
            if p.is_null() || SetClipboardData(13, bloco).is_null() {
                GlobalFree(bloco);
            }
        }
        CloseClipboard();
    }
}

/// A janela "Salvar como"; `None` se a pessoa cancelou.
pub fn salvar_como(dono: HWND, titulo: &str, nome: &str, tipo: &str, extensao: &str) -> Option<PathBuf> {
    let mut arquivo = [0u16; 1024];
    copiar_em(&mut arquivo, nome);
    let filtro: Vec<u16> = format!("{tipo}\0*.{extensao}\0\0").encode_utf16().collect();
    let (titulo, extensao) = (w(titulo), w(extensao));
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = dono;
    o.lpstrFile = arquivo.as_mut_ptr();
    o.nMaxFile = arquivo.len() as u32;
    o.lpstrFilter = filtro.as_ptr();
    o.lpstrTitle = titulo.as_ptr();
    o.lpstrDefExt = extensao.as_ptr();
    o.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if unsafe { GetSaveFileNameW(&mut o) } == 0 {
        return None;
    }
    let fim = arquivo.iter().position(|&c| c == 0).unwrap_or(0);
    Some(PathBuf::from(String::from_utf16_lossy(&arquivo[..fim])))
}

/// Abre um endereço ou arquivo com o programa padrão.
pub fn abrir(alvo: &str, parametros: &str) -> bool {
    let parametros = w(parametros);
    unsafe {
        ShellExecuteW(null_mut(), w("open").as_ptr(), w(alvo).as_ptr(), parametros.as_ptr(), null(),
            SW_SHOWNORMAL) as isize > 32
    }
}

unsafe extern "system" fn um_monitor(m: HMONITOR, _: HDC, _: *mut RECT, lista: LPARAM) -> BOOL {
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(m, &mut info) != 0 {
        let v = &mut *(lista as *mut Vec<(bool, RECT)>);
        v.push((info.dwFlags & 1 != 0, info.rcWork));
    }
    1
}

/// As áreas úteis dos monitores (sem a barra de tarefas), a principal primeiro, divididas pela escala.
pub fn telas(escala: f64) -> Vec<Area> {
    let mut v: Vec<(bool, RECT)> = Vec::new();
    unsafe {
        EnumDisplayMonitors(null_mut(), null(), Some(um_monitor), &mut v as *mut _ as LPARAM);
    }
    v.sort_by_key(|(principal, _)| !principal);
    let mut areas: Vec<Area> = v.into_iter().map(|(_, r)| Area { x: r.left as f64 / escala, y: r.top as f64 / escala,
        l: (r.right - r.left) as f64 / escala, a: (r.bottom - r.top) as f64 / escala }).collect();
    if areas.is_empty() {
        areas.push(Area { x: 0.0, y: 0.0, l: 1280.0, a: 720.0 });
    }
    areas
}

fn monitor_info(janela: HWND) -> RECT {
    unsafe {
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(janela, MONITOR_DEFAULTTONEAREST), &mut info);
        info.rcMonitor
    }
}

pub fn monitor_de(janela: HWND) -> (i32, i32) {
    let r = monitor_info(janela);
    (r.left, r.top)
}

fn classe(janela: HWND) -> String {
    let mut nome = [0u16; 128];
    let n = unsafe { GetClassNameW(janela, nome.as_mut_ptr(), 128) };
    String::from_utf16_lossy(&nome[..n.max(0) as usize])
}

/// Como está uma janela; `None` se ela não existe mais ou é do próprio EnergyFlow.
pub fn olhar(janela: HWND) -> Option<Janela> {
    if janela.is_null() {
        return None;
    }
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(janela, &mut r) == 0 {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(janela, &mut pid);
        if pid == GetCurrentProcessId() {
            return None;
        }
        let m = monitor_info(janela);
        // janela com barra de título é só uma janela maximizada, mesmo cobrindo tudo
        let com_titulo = GetWindowLongW(janela, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
        let cobre = !com_titulo && r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        Some(Janela { monitor: (m.left, m.top), cobre, classe: classe(janela),
            visivel: IsWindowVisible(janela) != 0 && IsIconic(janela) == 0 })
    }
}

/// (identificador, janela em foco, jogo Direct3D em tela cheia exclusiva).
pub fn em_foco() -> (HWND, Option<Janela>, bool) {
    let mut estado = 0;
    let d3d = unsafe { SHQueryUserNotificationState(&mut estado) } == 0 && estado == 3;
    let h = unsafe { GetForegroundWindow() };
    (h, olhar(h), d3d)
}

/// Você está na área de trabalho (inclusive depois de Win+D).
pub fn area_de_trabalho_em_foco() -> bool {
    let c = classe(unsafe { GetForegroundWindow() });
    AREA_DE_TRABALHO.contains(&c.as_str())
}

/// Coloca a janela na frente de tudo ou atrás dos programas, sem roubar o foco.
pub fn empilhar(janela: HWND, na_frente: bool) {
    let sem_mexer = SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE;
    unsafe {
        if na_frente {
            SetWindowPos(janela, HWND_TOPMOST, 0, 0, 0, 0, sem_mexer);
        } else {
            SetWindowPos(janela, HWND_NOTOPMOST, 0, 0, 0, 0, sem_mexer); // deixa de ser "sempre no topo"
            SetWindowPos(janela, HWND_BOTTOM, 0, 0, 0, 0, sem_mexer); // vai para o fundo
        }
    }
}

/// (IP, broadcast) de cada placa de rede ativa.
pub fn placas() -> Vec<(Ipv4Addr, Option<Ipv4Addr>)> {
    let mut tamanho = 0u32;
    unsafe { GetIpAddrTable(null_mut(), &mut tamanho, 0) };
    let mut memoria = vec![0u64; tamanho as usize / 8 + 8];
    let tabela = memoria.as_mut_ptr() as *mut MIB_IPADDRTABLE;
    let mut lista = Vec::new();
    unsafe {
        if GetIpAddrTable(tabela, &mut tamanho, 0) != 0 {
            return lista;
        }
        let linhas = std::ptr::addr_of!((*tabela).table) as *const windows_sys::Win32::NetworkManagement::IpHelper::MIB_IPADDRROW_XP;
        for i in 0..(*tabela).dwNumEntries as usize {
            let l = &*linhas.add(i);
            let ip = Ipv4Addr::from(l.dwAddr.to_ne_bytes());
            let mascara = u32::from(Ipv4Addr::from(l.dwMask.to_ne_bytes()));
            if ip.is_unspecified() || ip.is_loopback() || ip.is_link_local() {
                continue;
            }
            let todos = (mascara != 0).then(|| Ipv4Addr::from(u32::from(ip) | !mascara));
            lista.push((ip, todos));
        }
    }
    lista
}

/// A dica que aparece com o mouse parado em cima da janela.
pub fn dica(janela: HWND, texto: &str) {
    let mut texto = w(texto);
    unsafe {
        let classes = INITCOMMONCONTROLSEX { dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_WIN95_CLASSES };
        InitCommonControlsEx(&classes);
        let balao = CreateWindowExW(WS_EX_TOPMOST, w("tooltips_class32").as_ptr(), null(),
            WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX, 0, 0, 0, 0, janela, null_mut(), null_mut(), null());
        if balao.is_null() {
            return;
        }
        let mut t: TTTOOLINFOW = std::mem::zeroed();
        t.cbSize = std::mem::size_of::<TTTOOLINFOW>() as u32;
        t.uFlags = TTF_IDISHWND | TTF_SUBCLASS;
        t.hwnd = janela;
        t.uId = janela as usize;
        t.lpszText = texto.as_mut_ptr();
        SendMessageW(balao, TTM_SETMAXTIPWIDTH, 0, 280);
        SendMessageW(balao, TTM_ADDTOOLW, 0, &t as *const _ as isize);
    }
}
