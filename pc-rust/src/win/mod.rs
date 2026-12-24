//! Liga tudo no Windows: janela, bandeja, avisos, mascote solto e o laço de mensagens.
//!
//! As mensagens entram numa fila e são tratadas fora do `wndproc`: menus, diálogos e o
//! arrasto da janela têm laços próprios, que chamam o `wndproc` de novo.

mod camada;
mod sistema;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::Instant;

use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, GetDC, GetDeviceCaps, InvalidateRect, ReleaseDC,
    SetDIBitsToDevice, DIB_RGB_COLORS, PAINTSTRUCT, VREFRESH};
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent,
    TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_CONTROL, VK_DELETE, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT,
    VK_RETURN, VK_RIGHT, VK_TAB};
use windows_sys::Win32::UI::Shell::{Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_LARGE_ICON,
    NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use energyflow::desenho::mascote::{Humor, Mascote};
use energyflow::desenho::tela::Tela;
use energyflow::desenho::tema::{tema, Tema};
use energyflow::nucleo::banco::Banco;
use energyflow::nucleo::estado::{Estado, Prefs};
use energyflow::nucleo::passeio::{tela_cheia, Janela as Vista, Passeio, SISTEMA};
use energyflow::nucleo::{demo, eventos};
use energyflow::relatorio;
use energyflow::servico::{Atualizador, Msg, Pedidos, Rede};
use energyflow::ui::{self, aviso, logo, Acao, Alvo, Info, Janela, Tecla, MAIOR, MENOR};

use camada::Camada;
use sistema::w;

const CLASSE: &str = "EnergyFlowJanela";
const CLASSE_CAMADA: &str = "EnergyFlowCamada";
const WM_BANDEJA: u32 = WM_APP + 1;
const WM_MOSTRAR: u32 = WM_APP + 2;
const WM_MOUSELEAVE_: u32 = 0x02A3;
const NIN_BALLOONUSERCLICK_: u32 = 0x0405;
const VERSOES: &str = "https://github.com/MorfyLabs/EnergyFlow/releases";
const TAMANHOS: [(&str, i32); 4] = [("Mini", 32), ("Pequeno", 45), ("Médio", 60), ("Grande", 90)];

type Mensagem = (usize, u32, WPARAM, LPARAM);

/// A imagem pronta da janela principal, já na ordem de cores do Windows.
#[derive(Default)]
struct Quadro {
    bgra: Vec<u8>,
    largura: i32,
    altura: i32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static FILA: RefCell<VecDeque<Mensagem>> = const { RefCell::new(VecDeque::new()) };
    static QUADRO: RefCell<Quadro> = RefCell::new(Quadro::default());
    static CURSOR: Cell<usize> = const { Cell::new(32512) }; // a seta (IDC_ARROW)
    static TASKBAR_CRIADA: Cell<u32> = const { Cell::new(0) };
}

/// O que abre um laço próprio do Windows: roda sem o programa estar "em uso".
enum Modal {
    MenuBandeja,
    MenuMascote,
    Confirmar(&'static str, Acao),
    Pdf,
    Csv,
}

struct Pet {
    janela: HWND,
    camada: Option<Camada>,
    imagem: Pixmap,
    mascote: Mascote,
    passeio: Passeio,
    conhecidas: HashMap<isize, Vista>,
    pego: Option<(f64, f64)>,
    arrastou: bool,
    na_frente: Option<bool>,
    escondido: bool,
    andou: bool,
    antes: f64,
    olhou: f64,
    custo: f64,
    proximo: f64,
}

struct Balao {
    janela: HWND,
    camada: Camada,
    imagem: Pixmap,
    titulo: String,
    texto: String,
    mascote: Mascote,
    passado: f64,
    antes: f64,
    nasceu: f64,
    saindo: Option<f64>,
    y: f64, // posição atual, em pixels
}

struct App {
    pasta: PathBuf,
    salvo: String,
    real: Estado,
    exemplo: Option<(Estado, f64)>,
    rede: Rede,
    atualizador: Atualizador,
    relogio: Instant,
    janela: HWND,
    /// Janela que nunca aparece: dona dos menus, para eles não trazerem a principal para a frente.
    ajudante: HWND,
    menu_aberto: bool,
    tela: Janela,
    fixo: Option<Pixmap>,
    quadro: Option<Pixmap>,
    sujo: bool,
    suja_area: Option<ui::Ret>,
    proximo_mascote: f64,
    custo: f64,
    rastreando: bool,
    pet: Option<Pet>,
    avisos: Vec<Balao>,
    proximo_aviso: f64,
    proximo_segundo: f64,
    placas_em: f64,
    busca: String,
    inicia: bool,
    icone_logo: HICON,
    icone_bandeja: HICON,
    chave_icone: Option<(i32, [u8; 3])>,
    dica: String,
    relogio_fino: bool,
    sair: bool,
    encerrado: bool,
}

fn quadro_ms() -> f64 {
    let hz = unsafe {
        let dc = GetDC(null_mut());
        let hz = GetDeviceCaps(dc, VREFRESH as i32);
        ReleaseDC(null_mut(), dc);
        hz
    };
    (1000.0 / (hz as f64).clamp(60.0, 240.0)).floor().max(4.0)
}

/// Um quadro a cada um, dois... quadros do monitor, conforme o peso do desenho.
fn intervalo(custo_ms: f64) -> f64 {
    let q = quadro_ms();
    q * (custo_ms * 1.8 / q).ceil().max(1.0)
}

fn pasta_dos_dados() -> PathBuf {
    let base = std::env::var_os("APPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    let pasta = base.join("EnergyFlow");
    let _ = std::fs::create_dir_all(&pasta);
    pasta
}

fn anotar(pasta: &std::path::Path, texto: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(pasta.join("energyflow.log")) {
        let _ = writeln!(f, "{} {texto}", chrono::Local::now().format("%d/%m %H:%M:%S"));
    }
}

fn agora() -> i64 {
    chrono::Utc::now().timestamp()
}

impl App {
    fn t(&self) -> f64 {
        self.relogio.elapsed().as_secs_f64()
    }

    fn estado(&self) -> &Estado {
        self.exemplo.as_ref().map_or(&self.real, |e| &e.0)
    }

    fn prefs(&self) -> &Prefs {
        &self.real.prefs
    }

    /// Os ajustes valem para os dados reais e para os de exemplo.
    fn mexer_prefs(&mut self, f: impl FnOnce(&mut Prefs)) {
        f(&mut self.real.prefs);
        if let Some((e, _)) = &mut self.exemplo {
            e.prefs = self.real.prefs.clone();
        }
    }

    fn tema(&self) -> Tema {
        tema(match self.prefs().tema {
            0 => true,
            2 => sistema::windows_claro(),
            _ => false,
        })
    }

    fn escala(&self) -> f32 {
        unsafe { GetDpiForWindow(self.janela) }.max(96) as f32 / 96.0
    }

    fn barra_de_titulo(&self) {
        let escuro: i32 = i32::from(!self.tema().claro);
        unsafe {
            DwmSetWindowAttribute(self.janela, 20, (&escuro as *const i32).cast(), 4);
        }
    }

    fn visivel(&self) -> bool {
        unsafe { IsWindowVisible(self.janela) != 0 && IsIconic(self.janela) == 0 }
    }

    fn mostrar(&mut self) {
        unsafe {
            ShowWindow(self.janela, if IsIconic(self.janela) != 0 { SW_RESTORE } else { SW_SHOW });
            SetForegroundWindow(self.janela);
        }
        self.tela.esquecer();
        self.sujo = true;
    }

    /// Fechada, a janela devolve a memória dos desenhos.
    fn esconder(&mut self) {
        unsafe { ShowWindow(self.janela, SW_HIDE) };
        self.liberar();
    }

    fn liberar(&mut self) {
        (self.fixo, self.quadro) = (None, None);
        self.tela.liberar();
        QUADRO.with(|q| *q.borrow_mut() = Quadro::default());
    }

    fn salvar(&mut self) {
        let Ok(texto) = serde_json::to_string(&self.real.prefs) else { return };
        if texto == self.salvo {
            return;
        }
        let (tmp, arquivo) = (self.pasta.join("config.tmp"), self.pasta.join("config.json"));
        // se falhar, tenta de novo no próximo segundo
        if std::fs::write(&tmp, &texto).and_then(|()| std::fs::rename(&tmp, &arquivo)).is_ok() {
            self.salvo = texto;
        }
    }

    fn contar_a_rede(&mut self) {
        let visivel = self.visivel() || self.pet.as_ref().is_some_and(|p| !p.escondido);
        let mut p = self.rede.pedidos.lock().unwrap_or_else(|e| e.into_inner());
        p.ip = self.real.prefs.ip.clone();
        p.precisa_procurar = self.real.precisa_procurar();
        p.visivel = visivel;
        p.pausada = self.exemplo.is_some();
        p.esp_ate = self.real.prefs.esp_ate;
    }

    fn demonstracao(&mut self, ligar: bool) {
        if ligar {
            let Ok(mut banco) = Banco::memoria() else { return };
            if demo::preencher(&mut banco, agora()).is_err() {
                return;
            }
            let t = self.t();
            let mut e = Estado::novo(banco, self.real.prefs.clone(), agora(), t);
            e.demo = true;
            e.aplicar_demo(0.0);
            self.exemplo = Some((e, t));
        } else {
            self.exemplo = None;
        }
        self.contar_a_rede();
        self.tela.ir(0, self.t());
        self.tela.esquecer();
    }

    // ------------------------------------------------------------ bandeja e avisos

    fn dados_da_bandeja(&self) -> NOTIFYICONDATAW {
        let mut n: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        n.hWnd = self.janela;
        n.uID = 1;
        n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        n.uCallbackMessage = WM_BANDEJA;
        n.hIcon = if self.icone_bandeja.is_null() { self.icone_logo } else { self.icone_bandeja };
        sistema::copiar_em(&mut n.szTip, &self.dica);
        n
    }

    fn por_na_bandeja(&self) {
        unsafe { Shell_NotifyIconW(NIM_ADD, &self.dados_da_bandeja()) };
    }

    fn atualizar_bandeja(&mut self) {
        let e = self.estado();
        let dica = if e.conectado {
            format!("EnergyFlow · {}% · {} V · {}", e.porcento, format!("{:.2}", e.volts).replace('.', ","), e.nome())
        } else {
            "EnergyFlow · sem conexão com o ESP32".into()
        };
        let chave = e.conectado.then(|| {
            let mut m = Mascote::novo(0, true);
            m.usar_tema(self.tema());
            m.definir(e.porcento, true, ui::humor_de(e), e.prefs.limite, e.fluxo());
            let cor = m.cores().0;
            (e.porcento, [cor.r, cor.g, cor.b])
        });
        if dica == self.dica && chave == self.chave_icone {
            return;
        }
        self.dica = dica;
        if chave != self.chave_icone {
            self.chave_icone = chave;
            let antigo = self.icone_bandeja;
            self.icone_bandeja = chave.map_or(null_mut(), |(pct, [r, g, b])| {
                camada::icone(&logo::bandeja(pct, energyflow::desenho::tema::Cor { r, g, b, a: 255 }))
            });
            unsafe {
                Shell_NotifyIconW(NIM_MODIFY, &self.dados_da_bandeja());
                if !antigo.is_null() {
                    DestroyIcon(antigo);
                }
            }
            return;
        }
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.dados_da_bandeja()) };
    }

    fn avisar(&mut self, tipo: u8) {
        let p = self.prefs();
        let pct = self.real.porcento;
        let (ligado, titulo, texto) = match tipo {
            eventos::QUEDA => (p.av_energia, "Possível falta de energia",
                format!("O roteador parece estar na bateria: {pct}%")),
            eventos::VOLTOU => (p.av_energia, "Energia voltou", "A bateria parece estar carregando".into()),
            eventos::CHEIA => (p.av_cheia, "Bateria carregada", "Carga completa".into()),
            eventos::BAIXA => (p.av_baixa, "Bateria baixa", format!("Restam {pct}% no nobreak")),
            eventos::SEM_SINAL => (p.av_sinal, "Nobreak sem sinal",
                "Ele desligou ou o computador saiu do Wi-Fi de casa".into()),
            _ => return,
        };
        if p.alertas && ligado {
            self.notificar(titulo, &texto);
        }
    }

    /// Aviso próprio, por cima de tudo; o do Windows se você preferir ou em tela cheia exclusiva.
    fn notificar(&mut self, titulo: &str, texto: &str) {
        if self.prefs().aviso_proprio && !sistema::em_foco().2 && self.novo_aviso(titulo, texto) {
            unsafe { MessageBeep(0) };
            return;
        }
        let mut n = self.dados_da_bandeja();
        n.uFlags |= NIF_INFO;
        n.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        n.hBalloonIcon = self.icone_logo;
        sistema::copiar_em(&mut n.szInfoTitle, titulo);
        sistema::copiar_em(&mut n.szInfo, texto);
        if unsafe { Shell_NotifyIconW(NIM_MODIFY, &n) } == 0 {
            anotar(&self.pasta, "ERRO o Windows recusou a notificação");
        }
    }

    fn escala_do_sistema() -> f64 {
        unsafe { GetDpiForSystem() }.max(96) as f64 / 96.0
    }

    fn novo_aviso(&mut self, titulo: &str, texto: &str) -> bool {
        let s = Self::escala_do_sistema();
        let (l, a) = ((aviso::LARGURA as f64 * s).round() as i32, (aviso::ALTURA as f64 * s).round() as i32);
        let Some(camada) = Camada::nova(l, a) else { return false };
        let Some(imagem) = Pixmap::new(l as u32, a as u32) else { return false };
        let janela = criar_camada(WS_EX_TOPMOST);
        if janela.is_null() {
            return false;
        }
        let e = self.estado();
        let mut mascote = Mascote::novo(e.prefs.modelo, false);
        mascote.solto = true; // sobra margem para o rabo e as faíscas
        mascote.definir(e.porcento, true, ui::humor_de(e), e.prefs.limite, e.fluxo());
        mascote.nivel = e.porcento as f32;
        let t = self.t();
        let area = sistema::telas(1.0)[0];
        let y = area.y + area.a - (aviso::ALTURA as f64 + 16.0) * s;
        self.avisos.insert(0, Balao { janela, camada, imagem, titulo: titulo.into(), texto: texto.into(), mascote,
            passado: 0.0, antes: t, nasceu: t, saindo: None, y });
        unsafe { ShowWindow(janela, SW_SHOWNOACTIVATE) };
        for velho in self.avisos.iter_mut().skip(3) {
            velho.saindo.get_or_insert(t);
        }
        self.proximo_aviso = 0.0;
        true
    }

    fn animar_avisos(&mut self, t: f64) {
        let s = Self::escala_do_sistema();
        let area = sistema::telas(1.0)[0];
        let tema = self.tema();
        let mut cursor = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut cursor) };
        let mut lugar = 0.0;
        for b in &mut self.avisos {
            let dt = (t - b.antes).clamp(0.0, 0.2);
            b.antes = t;
            let x_final = area.x + area.l - (aviso::LARGURA as f64 + 16.0) * s;
            let alvo = area.y + area.a - ((aviso::ALTURA as f64 + 10.0) * (lugar + 1.0) + 6.0) * s;
            if b.saindo.is_none() {
                lugar += 1.0;
                b.y += (alvo - b.y) * (1.0 - (-dt * 16.0).exp());
            }
            let (l, a) = (b.imagem.width() as f64, b.imagem.height() as f64);
            // com o mouse em cima ele espera você ler
            let em_cima = (cursor.x as f64) >= x_final && (cursor.x as f64) < x_final + l
                && (cursor.y as f64) >= b.y && (cursor.y as f64) < b.y + a;
            if !em_cima {
                b.passado += dt;
            }
            if b.passado >= aviso::DURACAO {
                b.saindo.get_or_insert(t);
            }
            let entrou = ui::suavizar((t - b.nasceu) / 0.38);
            let saiu = b.saindo.map_or(0.0, |q| ui::suavizar((t - q) / 0.26));
            let x = (area.x + area.l) + (x_final - area.x - area.l) * entrou + 60.0 * s * saiu;
            b.imagem.fill(tiny_skia::Color::TRANSPARENT);
            let mut p = Tela::nova(&mut b.imagem);
            p.escalar(s as f32, s as f32);
            b.mascote.usar_tema(tema);
            aviso::desenhar(&mut p, &tema, &b.titulo, &b.texto, &mut b.mascote,
                (1.0 - b.passado / aviso::DURACAO) as f32, t);
            b.camada.mostrar(b.janela, &b.imagem, x.round() as i32, b.y.round() as i32, (entrou * (1.0 - saiu)) as f32);
        }
        self.avisos.retain(|b| {
            let acabou = b.saindo.is_some_and(|q| t - q >= 0.26);
            if acabou {
                unsafe { DestroyWindow(b.janela) };
            }
            !acabou
        });
    }

    // ------------------------------------------------------------ mascote solto

    /// Liga, desliga e ajusta conforme as opções.
    fn aplicar_pet(&mut self) {
        if !self.prefs().pet {
            if let Some(p) = self.pet.take() {
                unsafe { DestroyWindow(p.janela) };
            }
            return;
        }
        let pr = self.prefs().clone();
        let s = Self::escala_do_sistema();
        let areas = sistema::telas(s);
        let raio = pr.pet_raio.clamp(MENOR, MAIOR) as f64;
        let t = self.t();
        if self.pet.is_none() {
            let janela = criar_camada(if pr.pet_por_cima { WS_EX_TOPMOST } else { 0 });
            if janela.is_null() {
                return;
            }
            // primeira vez: no canto de baixo da tela principal
            let x = pr.pet_x.map_or(areas[0].x + areas[0].l - raio * 2.0, |v| v as f64);
            let y = pr.pet_y.map_or(areas[0].y + areas[0].a - raio * 1.4, |v| v as f64);
            let semente = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
            let mut mascote = Mascote::novo(pr.modelo, false);
            mascote.solto = true;
            let Some(imagem) = Pixmap::new(1, 1) else { return };
            sistema::dica(janela, "Arraste para onde quiser. Clique: efeito especial. Roda do mouse: tamanho. \
                Botão direito: opções.");
            self.pet = Some(Pet { janela, camada: None, imagem, mascote, passeio: Passeio::novo(x, y, 50.0, 50.0, semente),
                conhecidas: HashMap::new(), pego: None, arrastou: false, na_frente: None, escondido: false,
                andou: false, antes: t, olhou: -1.0, custo: 0.0, proximo: 0.0 });
        }
        let Some(pet) = &mut self.pet else { return };
        let lado = (((raio * 2.9).round() + 2.0) * s).round() as u32;
        if pet.imagem.width() != lado {
            let Some(imagem) = Pixmap::new(lado, lado) else { return };
            pet.imagem = imagem;
            pet.camada = Camada::nova(lado as i32, lado as i32);
        }
        (pet.passeio.meia_l, pet.passeio.meia_a) = (raio * 1.1, raio * 1.1);
        pet.passeio.parado = pr.pet_parado;
        pet.passeio.seguindo = pr.pet_seguir;
        pet.mascote.estilo = pr.modelo.min(10);
        pet.passeio.prender(&areas);
        (pet.na_frente, pet.olhou, pet.proximo) = (None, -1.0, 0.0);
        unsafe { ShowWindow(pet.janela, SW_SHOWNOACTIVATE) };
    }

    fn guardar_lugar(&mut self) {
        let Some(p) = &self.pet else { return };
        let (x, y) = (p.passeio.x.round() as i64, p.passeio.y.round() as i64);
        self.mexer_prefs(|pr| (pr.pet_x, pr.pet_y) = (Some(x), Some(y)));
    }

    /// Um passo do mascote solto; devolve em quantos segundos vem o próximo.
    fn animar_pet(&mut self, t: f64) {
        let s = Self::escala_do_sistema();
        let tema = tema(false);
        let e = self.exemplo.as_ref().map_or(&self.real, |x| &x.0);
        let por_cima = e.prefs.pet_por_cima;
        let Some(pet) = &mut self.pet else { return };
        let dt = (t - pet.antes).clamp(0.0, 0.2);
        pet.antes = t;
        if t - pet.olhou >= 0.5 {
            pet.olhou = t;
            // há jogo em tela cheia no monitor onde o mascote está?
            let (frente, foco, d3d) = sistema::em_foco();
            pet.conhecidas.retain(|&h, v| match sistema::olhar(h as HWND) {
                Some(nova) if nova.cobre => {
                    *v = nova;
                    true
                }
                _ => false,
            });
            if let Some(f) = foco.as_ref().filter(|f| f.cobre && !SISTEMA.contains(&f.classe.as_str())) {
                pet.conhecidas.insert(frente as isize, f.clone());
            }
            let esconder = tela_cheia(foco.as_ref(), d3d, &pet.conhecidas).contains(&sistema::monitor_de(pet.janela));
            if esconder != pet.escondido {
                pet.escondido = esconder;
                unsafe { ShowWindow(pet.janela, if esconder { SW_HIDE } else { SW_SHOWNOACTIVATE }) };
                pet.na_frente = None;
            }
            if !pet.escondido {
                // só na área de trabalho: atrás dos programas, mas na frente quando é ela em uso
                let na_frente = por_cima || sistema::area_de_trabalho_em_foco();
                if por_cima || pet.na_frente != Some(na_frente) {
                    sistema::empilhar(pet.janela, na_frente);
                }
                pet.na_frente = Some(na_frente);
            }
        }
        if pet.escondido {
            pet.proximo = t + 0.5;
            return;
        }
        pet.mascote.definir(e.porcento, e.conectado, ui::humor_de(e), e.prefs.limite, e.fluxo());
        let areas = sistema::telas(s);
        let mut cursor = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut cursor) };
        let pode = pet.mascote.humor != Humor::Dormindo && !self.menu_aberto;
        pet.andou = pet.passeio.passo(dt, &areas, pode, Some((cursor.x as f64 / s, cursor.y as f64 / s)));
        pet.mascote.andando = pet.passeio.direcao;
        let inicio = Instant::now();
        let lado = pet.imagem.width() as f64 / s;
        let (x, y) = ((pet.passeio.x - lado / 2.0) * s, (pet.passeio.y - lado / 2.0) * s);
        pet.imagem.fill(tiny_skia::Color::TRANSPARENT);
        let mut p = Tela::nova(&mut pet.imagem);
        p.escalar(s as f32, s as f32);
        // a janela só anda de pixel em pixel: o que sobra vai no desenho, sem tremer
        p.mover(((x - x.floor()) / s) as f32, ((y - y.floor()) / s) as f32);
        pet.mascote.usar_tema(tema);
        pet.mascote.pintar(&mut p, lado as f32 - 1.0, lado as f32 - 1.0, t);
        if let Some(c) = &mut pet.camada {
            c.mostrar(pet.janela, &pet.imagem, x.floor() as i32, y.floor() as i32, 1.0);
        }
        pet.custo += (inicio.elapsed().as_secs_f64() * 1000.0 - pet.custo) * 0.1;
        // andando: um quadro por quadro do monitor; parado, 60 já basta e gasta bem menos
        let ritmo = intervalo(pet.custo);
        pet.proximo = t + if pet.andou { ritmo } else { ritmo.max(16.0) } / 1000.0;
    }

    fn mensagem_do_pet(&mut self, msg: u32, wp: WPARAM) -> Option<Modal> {
        let s = Self::escala_do_sistema();
        let mut c = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut c) };
        let (mx, my) = (c.x as f64 / s, c.y as f64 / s);
        let areas = sistema::telas(s);
        let pet = self.pet.as_mut()?;
        match msg {
            WM_LBUTTONDOWN => {
                pet.pego = Some((mx - pet.passeio.x, my - pet.passeio.y));
                pet.arrastou = false;
                pet.passeio.pegar();
                pet.mascote.andando = 0;
                unsafe { SetCapture(pet.janela) };
            }
            WM_MOUSEMOVE => {
                if let Some((dx, dy)) = pet.pego {
                    let (x, y) = (mx - dx, my - dy);
                    if (x - pet.passeio.x).abs() + (y - pet.passeio.y).abs() > 3.0 {
                        pet.arrastou = true;
                    }
                    pet.passeio.mover(x, y);
                    pet.proximo = 0.0;
                }
            }
            // perdeu o mouse no meio do arrasto (UAC, Alt+Tab): solta onde está
            WM_CAPTURECHANGED => {
                if pet.pego.take().is_some() {
                    pet.passeio.soltar(&areas);
                    self.guardar_lugar();
                }
            }
            WM_LBUTTONUP => {
                if pet.pego.take().is_some() {
                    unsafe { ReleaseCapture() };
                    pet.passeio.soltar(&areas);
                    if pet.arrastou {
                        pet.mascote.pular(); // um pulinho ao ser solto
                    } else {
                        pet.mascote.cutucar(); // clicado: mostra o efeito especial dele
                    }
                    self.guardar_lugar();
                }
            }
            WM_LBUTTONDBLCLK => self.mostrar(),
            WM_RBUTTONUP => return Some(Modal::MenuMascote),
            WM_MOUSEWHEEL => {
                let passo = if (wp >> 16) as i16 > 0 { 4 } else { -4 };
                let raio = (self.prefs().pet_raio + passo).clamp(MENOR, MAIOR);
                if raio != self.prefs().pet_raio {
                    self.trocar_no_pet(|p| p.pet_raio = raio);
                }
            }
            _ => {}
        }
        None
    }

    fn trocar_no_pet(&mut self, f: impl FnOnce(&mut Prefs)) {
        self.guardar_lugar();
        self.mexer_prefs(f);
        self.aplicar_pet();
        self.sujo = true;
    }

    // ------------------------------------------------------------ ações

    fn agir(&mut self, acao: Acao) -> Option<Modal> {
        self.sujo = true;
        match acao {
            Acao::Chave(chave, v) => {
                self.mexer_prefs(|p| {
                    match chave {
                        "av_energia" => p.av_energia = v,
                        "av_cheia" => p.av_cheia = v,
                        "av_baixa" => p.av_baixa = v,
                        "av_sinal" => p.av_sinal = v,
                        "bandeja" => p.bandeja = v,
                        "alertas" => p.alertas = v,
                        "aviso_proprio" => p.aviso_proprio = v,
                        "pet" => p.pet = v,
                        "pet_por_cima" => p.pet_por_cima = v,
                        "pet_parado" => (p.pet_parado, p.pet_seguir) = (v, p.pet_seguir && !v),
                        "pet_seguir" => (p.pet_seguir, p.pet_parado) = (v, p.pet_parado && !v),
                        _ => {}
                    }
                });
                if chave.starts_with("pet") {
                    self.guardar_lugar();
                    // trocar "por cima" exige recriar a janela
                    if chave == "pet_por_cima" {
                        if let Some(p) = self.pet.take() {
                            unsafe { DestroyWindow(p.janela) };
                        }
                    }
                    self.aplicar_pet();
                }
            }
            Acao::Tema(v) => {
                self.mexer_prefs(|p| p.tema = v);
                self.barra_de_titulo();
            }
            Acao::Modelo(m) => {
                self.mexer_prefs(|p| p.modelo = m);
                self.guardar_lugar();
                self.aplicar_pet();
            }
            Acao::Raio(r) => {
                if r != self.prefs().pet_raio {
                    self.trocar_no_pet(|p| p.pet_raio = r);
                }
            }
            Acao::Ip(ip) => {
                self.mexer_prefs(|p| p.ip = ip);
                self.contar_a_rede();
                self.rede.acordar();
            }
            Acao::Numero(id, v) => self.mexer_prefs(|p| match id {
                "mah" => p.mah = v,
                "watts" => p.watts = v,
                _ => p.limite = v as i32,
            }),
            Acao::IniciarComWindows(v) => {
                sistema::iniciar_com_o_windows(v);
                self.inicia = sistema::inicia_com_o_windows();
            }
            Acao::Procurar => {
                self.busca = "Procurando…".into();
                self.contar_a_rede();
                self.rede.pedidos.lock().unwrap_or_else(|e| e.into_inner()).procurar_ja = true;
                self.rede.acordar();
            }
            Acao::Testar => self.notificar("Teste do EnergyFlow", "Se apareceu, os alertas funcionam neste computador."),
            Acao::Pdf => return Some(Modal::Pdf),
            Acao::Csv => return Some(Modal::Csv),
            Acao::ApagarEventos => return Some(Modal::Confirmar("Apagar todos os eventos?", Acao::ApagarEventos)),
            Acao::ApagarHistorico => {
                return Some(Modal::Confirmar("Apagar todo o histórico de tensão?", Acao::ApagarHistorico));
            }
            Acao::Demo => {
                let ligar = self.exemplo.is_none();
                self.demonstracao(ligar);
            }
            Acao::Atualizar => self.atualizador.agir(),
            Acao::Versoes => {
                sistema::abrir(VERSOES, "");
            }
        }
        self.atualizar_bandeja();
        None
    }

    /// Depois do "Sim" na pergunta.
    fn apagar(&mut self, acao: &Acao) {
        let e = self.exemplo.as_mut().map_or(&mut self.real, |x| &mut x.0);
        let feito = match acao {
            Acao::ApagarEventos => e.banco.apagar_eventos(),
            _ => e.banco.apagar_historico(),
        };
        if let Err(erro) = feito {
            anotar(&self.pasta, &format!("não apagou: {erro}"));
        }
        e.versao += 1;
        self.sujo = true;
    }

    // ------------------------------------------------------------ janela

    fn tecla(&mut self, tecla: Tecla) -> Vec<Modal> {
        self.sujo = true;
        let acoes = self.tela.tecla(tecla);
        acoes.into_iter().filter_map(|a| self.agir(a)).collect()
    }

    fn cursor_para(&self) {
        let (x, y) = self.tela.mouse;
        let qual = match self.tela.sob(x, y) {
            Some(Alvo::Campo(_)) => IDC_IBEAM,
            Some(Alvo::Grafico(2)) if self.tela.arrastando() => IDC_SIZEWE,
            Some(Alvo::Grafico(_) | Alvo::Mascote | Alvo::Rolagem) | None => IDC_ARROW,
            Some(_) => IDC_HAND,
        };
        CURSOR.with(|c| c.set(qual as usize));
        unsafe { SetCursor(LoadCursorW(null_mut(), qual)) };
    }

    fn mensagem(&mut self, (janela, msg, wp, lp): Mensagem) -> Vec<Modal> {
        let janela = janela as HWND;
        let mut modais = Vec::new();
        if Some(janela) == self.pet.as_ref().map(|p| p.janela) {
            modais.extend(self.mensagem_do_pet(msg, wp));
            return modais;
        }
        if let Some(i) = self.avisos.iter().position(|b| b.janela == janela) {
            if msg == WM_LBUTTONUP {
                let s = Self::escala_do_sistema() as f32;
                let (x, y) = ((lp & 0xFFFF) as i16 as f32 / s, ((lp >> 16) & 0xFFFF) as i16 as f32 / s);
                let t = self.t();
                self.avisos[i].saindo.get_or_insert(t);
                if aviso::abre(x, y) {
                    self.mostrar();
                }
            }
            return modais;
        }
        if janela != self.janela {
            return modais;
        }
        let escala = self.escala();
        let ponto = || ((lp & 0xFFFF) as i16 as f32 / escala, ((lp >> 16) & 0xFFFF) as i16 as f32 / escala);
        let t = self.t();
        let ctrl = unsafe { GetKeyState(VK_CONTROL as i32) } < 0;
        match msg {
            WM_MOUSEMOVE => {
                if !self.rastreando {
                    let mut r = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE, hwndTrack: janela, dwHoverTime: 0 };
                    self.rastreando = unsafe { TrackMouseEvent(&mut r) } != 0;
                }
                let (x, y) = ponto();
                self.sujo |= self.tela.mover(x, y);
                if let Some(a) = self.tela.arrastar_barra(x) {
                    modais.extend(self.agir(a));
                }
                self.cursor_para();
            }
            WM_MOUSELEAVE_ => {
                self.rastreando = false;
                self.tela.saiu();
                self.sujo = true;
            }
            WM_LBUTTONDOWN => {
                unsafe { SetCapture(janela) };
                let (x, y) = ponto();
                let acoes = self.tela.apertar(x, y, t);
                let e = self.exemplo.as_ref().map_or(&self.real, |x| &x.0);
                self.tela.preencher_campo(e);
                for a in acoes {
                    modais.extend(self.agir(a));
                }
                self.sujo = true;
                self.cursor_para();
            }
            WM_CAPTURECHANGED => {
                self.tela.soltar();
                self.sujo = true;
            }
            WM_LBUTTONUP => {
                unsafe { ReleaseCapture() };
                self.tela.soltar();
                self.sujo = true;
            }
            WM_MOUSEWHEEL => {
                self.sujo |= self.tela.roda((wp >> 16) as i16 as f32 / 120.0);
            }
            WM_KEYDOWN => {
                let vk = wp as u16;
                let tecla = match vk {
                    VK_BACK => Some(Tecla::Apagar),
                    VK_DELETE => Some(Tecla::Excluir),
                    VK_LEFT => Some(Tecla::Esquerda),
                    VK_RIGHT => Some(Tecla::Direita),
                    VK_HOME => Some(Tecla::Inicio),
                    VK_END => Some(Tecla::Fim),
                    VK_RETURN => Some(Tecla::Enter),
                    VK_ESCAPE => Some(Tecla::Esc),
                    VK_TAB => Some(Tecla::Tab),
                    0x41 if ctrl => Some(Tecla::Tudo),
                    0x56 if ctrl => sistema::ler_area_de_transferencia(janela).map(Tecla::Colar),
                    0x43 if ctrl => {
                        if let Some(s) = self.tela.copiar() {
                            sistema::gravar_area_de_transferencia(janela, &s);
                        }
                        None
                    }
                    _ => None,
                };
                if let Some(k) = tecla {
                    modais.extend(self.tecla(k));
                }
            }
            WM_CHAR => {
                if let Some(c) = char::from_u32(wp as u32).filter(|c| !c.is_control() && !ctrl) {
                    modais.extend(self.tecla(Tecla::Letra(c)));
                }
            }
            WM_KILLFOCUS => {
                if let Some(a) = self.tela.confirmar() {
                    modais.extend(self.agir(a));
                }
                self.tela.soltar();
                self.sujo = true;
            }
            WM_SIZE => {
                if wp as u32 == SIZE_MINIMIZED {
                    self.liberar();
                } else {
                    self.sujo = true;
                }
            }
            WM_CLOSE => {
                if self.prefs().bandeja {
                    self.esconder();
                } else {
                    self.sair = true;
                }
            }
            WM_SETTINGCHANGE | WM_DISPLAYCHANGE => {
                self.barra_de_titulo();
                self.tela.liberar();
                self.sujo = true;
            }
            WM_ENDSESSION if wp != 0 => self.encerrar(),
            WM_MOSTRAR => self.mostrar(),
            WM_BANDEJA => match lp as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK | NIN_BALLOONUSERCLICK_ => self.mostrar(),
                WM_RBUTTONUP => modais.push(Modal::MenuBandeja),
                _ => {}
            },
            m if m == TASKBAR_CRIADA.with(Cell::get) => self.por_na_bandeja(),
            _ => {}
        }
        modais
    }

    fn desenhar_janela(&mut self, t: f64) {
        if !self.visivel() {
            return;
        }
        let mut r: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(self.janela, &mut r) };
        let (l, a) = (r.right.max(1) as u32, r.bottom.max(1) as u32);
        let escala = self.escala();
        let tema = self.tema();
        let e = self.exemplo.as_ref().map_or(&self.real, |x| &x.0);
        self.tela.carregar(e, agora(), t);
        if self.tela.consultar_depois(e, agora(), t) {
            self.sujo = true;
        }
        let tam_mudou = self.fixo.as_ref().is_none_or(|p| (p.width(), p.height()) != (l, a));
        let tudo = tam_mudou || self.sujo || self.tela.animando();
        let mascote = self.tela.tem_mascote() && t >= self.proximo_mascote;
        if !tudo && !mascote {
            return;
        }
        let (texto, botao) = self.atualizador.ver(|s| (s.texto.clone(), s.botao.clone()));
        let info = Info { estado: e, tema, agora: agora(), inicia_com_windows: self.inicia, atualizacao: &texto,
            botao_atualizar: &botao, busca: &self.busca };
        if tam_mudou {
            (self.fixo, self.quadro) = (Pixmap::new(l, a), Pixmap::new(l, a));
        }
        let (Some(fixo), Some(quadro)) = (&mut self.fixo, &mut self.quadro) else { return };
        let inicio = Instant::now();
        let mut mudou = ui::ret(0.0, 0.0, l as f32, a as f32);
        if tudo {
            self.tela.desenhar(fixo, escala, &info, t);
            quadro.data_mut().copy_from_slice(fixo.data());
            self.sujo = false;
            self.suja_area = self.tela.vivo(quadro, escala, &info, t);
        } else {
            // devolve o fundo onde o mascote estava e desenha de novo
            if let Some(antes) = self.suja_area {
                copiar_area(fixo, quadro, antes);
                mudou = antes;
            }
            self.suja_area = self.tela.vivo(quadro, escala, &info, t);
        }
        let custo = inicio.elapsed().as_secs_f64() * 1000.0;
        if !tudo {
            self.custo += (custo - self.custo) * 0.1;
        }
        self.proximo_mascote = t + intervalo(self.custo) / 1000.0;
        mostrar_quadro(self.janela, quadro, mudou);
    }

    /// O que acontece uma vez por segundo.
    fn segundo(&mut self, t: f64) {
        if let Some((e, inicio)) = &mut self.exemplo {
            e.aplicar_demo(t - *inicio);
            self.sujo = true;
        } else if !self.real.conectado {
            self.sujo = true;
        }
        if t - self.placas_em >= 10.0 {
            // a rede pode mudar (Wi-Fi, VPN, cabo)
            self.placas_em = t;
            self.rede.pedidos.lock().unwrap_or_else(|e| e.into_inner()).placas = sistema::placas();
        }
        self.contar_a_rede();
        self.salvar();
        self.atualizar_bandeja();
    }

    /// Faz o que está na hora e devolve em quantos milissegundos precisa voltar.
    fn quadro(&mut self) -> u32 {
        let t = self.t();
        while let Ok(msg) = self.rede.recebidas.try_recv() {
            match msg {
                Msg::Leitura(resposta, ip) => {
                    if self.exemplo.is_none() && ip == self.real.prefs.ip {
                        let antes = self.real.porcento;
                        let tinha = self.real.conectado;
                        self.real.aplicar(resposta, agora(), t);
                        self.sujo |= antes != self.real.porcento || tinha != self.real.conectado || tinha;
                        self.atualizar_bandeja();
                    }
                }
                Msg::Achou(ip) => {
                    self.busca = format!("Encontrado: {ip}");
                    self.mexer_prefs(|p| p.ip = ip);
                    self.sujo = true;
                }
                Msg::NaoAchou => {
                    self.busca = "Não encontrado. Confira se o computador está no mesmo Wi-Fi.".into();
                    self.sujo = true;
                }
                Msg::Historico(linhas) => {
                    if self.exemplo.is_none() {
                        match self.real.importar(&linhas) {
                            Ok(n) => self.sujo |= n > 0,
                            Err(e) => anotar(&self.pasta, &format!("não importou o histórico: {e}")),
                        }
                    }
                }
            }
        }
        for tipo in std::mem::take(&mut self.real.avisos) {
            self.avisar(tipo);
        }
        let (mudou, instalar) = self.atualizador.ver(|s| (std::mem::take(&mut s.mudou), s.instalar.take()));
        self.sujo |= mudou;
        if let Some(instalador) = instalar {
            if sistema::abrir(&instalador.to_string_lossy(), "/SILENT") {
                self.sair = true;
            } else {
                self.atualizador.falhou_ao_abrir();
            }
        }
        if t >= self.proximo_segundo {
            self.proximo_segundo = t + 1.0;
            self.segundo(t);
        }
        self.desenhar_janela(t);
        if self.pet.as_ref().is_some_and(|p| t >= p.proximo) {
            self.animar_pet(t);
        }
        if !self.avisos.is_empty() && t >= self.proximo_aviso {
            self.proximo_aviso = t + quadro_ms() / 1000.0;
            self.animar_avisos(t);
        }

        let t2 = self.t();
        let mut espera = self.proximo_segundo - t2;
        let mut animando = false;
        if self.visivel() {
            if self.sujo || self.tela.animando() {
                (espera, animando) = (espera.min(quadro_ms() / 1000.0), true);
            } else if self.tela.tem_mascote() {
                (espera, animando) = (espera.min(self.proximo_mascote - t2), true);
            } else if self.tela.espera_consulta() {
                espera = espera.min(0.03);
            }
        }
        if let Some(p) = &self.pet {
            espera = espera.min(p.proximo - t2);
            animando |= !p.escondido;
        }
        if !self.avisos.is_empty() {
            (espera, animando) = (espera.min(self.proximo_aviso - t2), true);
        }
        // passo de 1 ms só enquanto algo se mexe: o normal do Windows deixa a animação irregular
        if animando != self.relogio_fino {
            self.relogio_fino = animando;
            unsafe {
                if animando { timeBeginPeriod(1) } else { timeEndPeriod(1) };
            }
        }
        (espera.max(0.001) * 1000.0).ceil() as u32
    }

    fn encerrar(&mut self) {
        self.sair = true;
        if std::mem::replace(&mut self.encerrado, true) {
            return;
        }
        self.real.salvar_minuto(agora(), self.relogio.elapsed().as_secs_f64());
        self.guardar_lugar();
        self.salvar();
        unsafe { Shell_NotifyIconW(NIM_DELETE, &self.dados_da_bandeja()) };
    }
}

fn copiar_area(de: &Pixmap, para: &mut Pixmap, r: ui::Ret) {
    let (l, a) = (de.width() as usize, de.height() as usize);
    let (x0, x1) = ((r.x.max(0.0) as usize).min(l), (r.direita().max(0.0).ceil() as usize).min(l));
    let (y0, y1) = ((r.y.max(0.0) as usize).min(a), (r.base().max(0.0).ceil() as usize).min(a));
    let dados = para.data_mut();
    for y in y0..y1 {
        let (i, f) = ((y * l + x0) * 4, (y * l + x1) * 4);
        dados[i..f].copy_from_slice(&de.data()[i..f]);
    }
}

/// Passa o trecho desenhado para a imagem que o Windows pinta.
fn mostrar_quadro(janela: HWND, imagem: &Pixmap, r: ui::Ret) {
    let (l, a) = (imagem.width() as usize, imagem.height() as usize);
    let (x0, x1) = ((r.x.max(0.0) as usize).min(l), (r.direita().max(0.0).ceil() as usize).min(l));
    let (y0, y1) = ((r.y.max(0.0) as usize).min(a), (r.base().max(0.0).ceil() as usize).min(a));
    let area = QUADRO.with(|q| {
        let mut q = q.borrow_mut();
        let novo = (q.largura, q.altura) != (l as i32, a as i32);
        if novo {
            *q = Quadro { bgra: vec![0; l * a * 4], largura: l as i32, altura: a as i32 };
        }
        let (x0, x1, y0, y1) = if novo { (0, l, 0, a) } else { (x0, x1, y0, y1) };
        for y in y0..y1 {
            let (i, f) = ((y * l + x0) * 4, (y * l + x1) * 4);
            for (d, o) in q.bgra[i..f].chunks_exact_mut(4).zip(imagem.data()[i..f].chunks_exact(4)) {
                d.copy_from_slice(&[o[2], o[1], o[0], 255]);
            }
        }
        RECT { left: x0 as i32, top: y0 as i32, right: x1 as i32, bottom: y1 as i32 }
    });
    unsafe { InvalidateRect(janela, &area, 0) };
}

fn pintar(janela: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(janela, &mut ps);
        QUADRO.with(|q| {
            let q = q.borrow();
            if !q.bgra.is_empty() {
                let info = camada::cabecalho(q.largura, q.altura);
                SetDIBitsToDevice(dc, 0, 0, q.largura as u32, q.altura as u32, 0, 0, 0, q.altura as u32,
                    q.bgra.as_ptr().cast(), &info, DIB_RGB_COLORS);
            }
        });
        EndPaint(janela, &ps);
    }
}

fn enfileirar(janela: HWND, msg: u32, wp: WPARAM, lp: LPARAM) {
    FILA.with(|f| f.borrow_mut().push_back((janela as usize, msg, wp, lp)));
    bombear();
}

/// Com o programa livre, faz algo nele; um erro inesperado vai para o registro e não derruba nada.
fn com_app<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(|| APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))))
        .ok()
        .flatten()
}

fn livre() -> bool {
    APP.with(|a| a.try_borrow_mut().is_ok())
}

fn bombear() {
    while livre() {
        let Some(m) = FILA.with(|f| f.borrow_mut().pop_front()) else { break };
        let modais = com_app(|a| if m.1 == WM_TIMER { a.quadro(); Vec::new() } else { a.mensagem(m) });
        for modal in modais.unwrap_or_default() {
            abrir_modal(modal);
        }
        if com_app(|a| a.sair) == Some(true) {
            unsafe { PostQuitMessage(0) };
        }
    }
}

/// Menus e diálogos têm um laço próprio: um relógio mantém as animações andando.
fn abrir_modal(modal: Modal) {
    let Some((janela, ajudante)) = com_app(|a| (a.janela, a.ajudante)) else { return };
    unsafe { SetTimer(janela, 1, 16, None) };
    match modal {
        Modal::MenuBandeja => menu_da_bandeja(ajudante),
        Modal::MenuMascote => {
            com_app(|a| a.menu_aberto = true);
            menu_do_mascote(ajudante);
            com_app(|a| a.menu_aberto = false);
        }
        Modal::Confirmar(pergunta, acao) => {
            let sim = unsafe {
                MessageBoxW(janela, w(pergunta).as_ptr(), w("EnergyFlow").as_ptr(), MB_YESNO | MB_ICONQUESTION) == IDYES
            };
            if sim {
                com_app(|a| a.apagar(&acao));
            }
        }
        Modal::Pdf => {
            let nome = format!("nobreak-{}.pdf", chrono::Local::now().format("%Y-%m-%d"));
            if let Some(caminho) = sistema::salvar_como(janela, "Salvar relatório", &nome, "PDF", "pdf") {
                let pdf = com_app(|a| relatorio::gerar(a.estado(), agora()));
                if let Some(pdf) = pdf {
                    match std::fs::write(&caminho, pdf) {
                        Ok(()) => {
                            sistema::abrir(&caminho.to_string_lossy(), "");
                        }
                        Err(e) => erro(janela, &format!("Não deu para salvar: {e}")),
                    }
                }
            }
        }
        Modal::Csv => {
            if let Some(caminho) = sistema::salvar_como(janela, "Exportar histórico", "nobreak.csv", "CSV", "csv") {
                if let Some(Ok(csv)) = com_app(|a| a.estado().banco.exportar()) {
                    // com a marca de UTF-8, o Excel entende os acentos
                    if let Err(e) = std::fs::write(&caminho, format!("\u{feff}{csv}")) {
                        erro(janela, &format!("Não deu para salvar: {e}"));
                    }
                }
            }
        }
    }
    unsafe { KillTimer(janela, 1) };
    bombear();
}

fn erro(janela: HWND, texto: &str) {
    unsafe { MessageBoxW(janela, w(texto).as_ptr(), w("EnergyFlow").as_ptr(), MB_OK | MB_ICONWARNING) };
}

unsafe fn item(menu: HMENU, id: usize, texto: &str, marcado: bool) {
    AppendMenuW(menu, MF_STRING | if marcado { MF_CHECKED } else { 0 }, id, w(texto).as_ptr());
}

/// Mostra o menu no mouse e devolve o item escolhido (0 = nenhum).
unsafe fn escolher(menu: HMENU, janela: HWND) -> usize {
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    SetForegroundWindow(janela); // assim ele fecha ao clicar fora
    let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, janela, null());
    PostMessageW(janela, WM_NULL, 0, 0);
    DestroyMenu(menu);
    id as usize
}

fn menu_da_bandeja(janela: HWND) {
    let Some(pet) = com_app(|a| a.prefs().pet) else { return };
    let id = unsafe {
        let m = CreatePopupMenu();
        item(m, 1, "Abrir o EnergyFlow", false);
        item(m, 2, "Mascote na área de trabalho", pet);
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        item(m, 3, "Sair", false);
        escolher(m, janela)
    };
    com_app(|a| match id {
        1 => a.mostrar(),
        2 => a.trocar_no_pet(|p| p.pet = !pet),
        3 => a.encerrar(),
        _ => {}
    });
}

fn menu_do_mascote(janela: HWND) {
    let Some(p) = com_app(|a| a.prefs().clone()) else { return };
    let id = unsafe {
        let m = CreatePopupMenu();
        item(m, 1, "Ficar parado aqui", p.pet_parado);
        item(m, 2, "Seguir o mouse", p.pet_seguir);
        item(m, 3, "Ficar por cima dos programas", p.pet_por_cima);
        let tamanhos = CreatePopupMenu();
        for (i, (nome, raio)) in TAMANHOS.iter().enumerate() {
            item(tamanhos, 10 + i, nome, p.pet_raio == *raio);
        }
        AppendMenuW(m, MF_POPUP, tamanhos as usize, w("Tamanho").as_ptr());
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        item(m, 4, "Abrir o EnergyFlow", false);
        item(m, 5, "Esconder o mascote", false);
        escolher(m, janela)
    };
    com_app(|a| {
        let modal = match id {
            1 => a.agir(Acao::Chave("pet_parado", !p.pet_parado)),
            2 => a.agir(Acao::Chave("pet_seguir", !p.pet_seguir)),
            3 => a.agir(Acao::Chave("pet_por_cima", !p.pet_por_cima)),
            4 => {
                a.mostrar();
                None
            }
            5 => a.agir(Acao::Chave("pet", false)),
            10..=13 => a.agir(Acao::Raio(TAMANHOS[id - 10].1)),
            _ => None,
        };
        debug_assert!(modal.is_none());
    });
}

unsafe extern "system" fn proc_janela(janela: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            pintar(janela);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => {
            SetCursor(LoadCursorW(null_mut(), CURSOR.with(Cell::get) as *const u16));
            return 1;
        }
        WM_GETMINMAXINFO => {
            let escala = GetDpiForWindow(janela).max(96) as f32 / 96.0;
            let mut r = RECT { left: 0, top: 0, right: (1060.0 * escala) as i32, bottom: (680.0 * escala) as i32 };
            AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, 0, 0, GetDpiForWindow(janela).max(96));
            let area = sistema::telas(1.0)[0];
            let info = &mut *(lp as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: (r.right - r.left).min(area.l as i32), y: (r.bottom - r.top).min(area.a as i32) };
            return 0;
        }
        WM_DPICHANGED => {
            let r = &*(lp as *const RECT);
            SetWindowPos(janela, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE);
            enfileirar(janela, WM_DISPLAYCHANGE, 0, 0);
            return 0;
        }
        WM_ENTERSIZEMOVE | WM_ENTERMENULOOP => {
            SetTimer(janela, 1, 16, None);
        }
        WM_EXITSIZEMOVE | WM_EXITMENULOOP => {
            KillTimer(janela, 1);
        }
        WM_CLOSE => {
            enfileirar(janela, msg, wp, lp);
            return 0;
        }
        WM_QUERYENDSESSION => return 1,
        WM_TIMER | WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEWHEEL | WM_KEYDOWN | WM_CHAR
        | WM_KILLFOCUS | WM_SIZE | WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_ENDSESSION | WM_MOSTRAR
        | WM_BANDEJA | WM_MOUSELEAVE_ | WM_CAPTURECHANGED => {
            enfileirar(janela, msg, wp, lp);
            if msg != WM_SIZE {
                return 0;
            }
        }
        m if m == TASKBAR_CRIADA.with(Cell::get) && m != 0 => enfileirar(janela, m, wp, lp),
        _ => {}
    }
    DefWindowProcW(janela, msg, wp, lp)
}

unsafe extern "system" fn proc_camada(janela: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONUP | WM_MOUSEMOVE | WM_MOUSEWHEEL
        | WM_CAPTURECHANGED => {
            enfileirar(janela, msg, wp, lp);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(janela, msg, wp, lp)
}

/// Janela transparente, sem borda, fora da barra de tarefas e que não rouba o foco.
fn criar_camada(extra: u32) -> HWND {
    unsafe {
        CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | extra, w(CLASSE_CAMADA).as_ptr(),
            w("EnergyFlow").as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), GetModuleHandleW(null()), null())
    }
}

unsafe fn registrar_classe(nome: &str, f: WNDPROC, estilo: u32, cursor: *const u16) {
    let mut c: WNDCLASSEXW = std::mem::zeroed();
    let nome = w(nome);
    c.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
    c.style = estilo;
    c.lpfnWndProc = f;
    c.hInstance = GetModuleHandleW(null());
    c.hIcon = LoadIconW(c.hInstance, 1 as *const u16);
    c.hCursor = LoadCursorW(null_mut(), cursor);
    c.lpszClassName = nome.as_ptr();
    RegisterClassExW(&c);
}

pub fn principal() {
    let escondido = std::env::args().any(|a| a == "--bandeja");
    unsafe {
        CreateMutexW(null(), 0, w("EnergyFlow-MorfyLabs").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // já está aberto: só mostra a janela
            let outra = FindWindowW(w(CLASSE).as_ptr(), null());
            if !outra.is_null() {
                AllowSetForegroundWindow(ASFW_ANY);
                PostMessageW(outra, WM_MOSTRAR, 0, 0);
            }
            return;
        }
    }
    let pasta = pasta_dos_dados();
    let registro = pasta.join("energyflow.log");
    if std::fs::metadata(&registro).is_ok_and(|m| m.len() > 500_000) {
        let _ = std::fs::remove_file(&registro);
    }
    anotar(&pasta, &format!("iniciando {}", env!("CARGO_PKG_VERSION")));
    let onde = pasta.clone();
    let ultimo = std::sync::Mutex::new(String::new());
    std::panic::set_hook(Box::new(move |info| {
        // um erro que se repete a cada quadro entra uma vez só
        let texto = format!("ERRO {info}");
        let mut u = ultimo.lock().unwrap_or_else(|e| e.into_inner());
        if *u != texto {
            anotar(&onde, &texto);
            *u = texto;
        }
    }));
    unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };

    let app = match montar(pasta.clone()) {
        Ok(a) => a,
        Err(e) => {
            anotar(&pasta, &format!("ERRO ao abrir: {e}"));
            erro(null_mut(), &format!("Não deu para abrir o EnergyFlow: {e}"));
            return;
        }
    };
    APP.with(|a| *a.borrow_mut() = Some(app));
    com_app(|a| {
        a.barra_de_titulo();
        a.por_na_bandeja();
        a.aplicar_pet();
        if !escondido {
            a.mostrar();
        }
    });
    bombear();

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        let mut pronto = false;
        'laco: loop {
            let feito = com_app(|a| a.quadro());
            // só depois do primeiro quadro desenhado sem erro
            if !pronto && feito.is_some() {
                pronto = true;
                anotar(&pasta, "pronto");
            }
            let espera = feito.unwrap_or(100);
            bombear();
            if com_app(|a| a.sair) == Some(true) {
                break;
            }
            MsgWaitForMultipleObjectsEx(0, null(), espera, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    break 'laco;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    com_app(|a| a.encerrar());
}

fn montar(pasta: PathBuf) -> Result<App, String> {
    let prefs = Prefs::de_json(&std::fs::read_to_string(pasta.join("config.json")).unwrap_or_default());
    let banco = Banco::abrir(&pasta.join("historico.db")).map_err(|e| format!("histórico: {e}"))?;
    if let Err(e) = banco.limpar_antigos(agora()) {
        anotar(&pasta, &format!("não limpou o histórico antigo: {e}"));
    }
    let relogio = Instant::now();
    let real = Estado::novo(banco, prefs, agora(), 0.0);
    let janela = unsafe {
        registrar_classe(CLASSE, Some(proc_janela), 0, IDC_ARROW);
        registrar_classe(CLASSE_CAMADA, Some(proc_camada), CS_DBLCLKS, IDC_HAND);
        TASKBAR_CRIADA.with(|t| t.set(RegisterWindowMessageW(w("TaskbarCreated").as_ptr())));
        let dpi = GetDpiForSystem().max(96);
        let escala = dpi as f32 / 96.0;
        let mut r = RECT { left: 0, top: 0, right: (1200.0 * escala) as i32, bottom: (760.0 * escala) as i32 };
        AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, 0, 0, dpi);
        let area = sistema::telas(1.0)[0];
        let l = (r.right - r.left).min(area.l as i32);
        let a = (r.bottom - r.top).min(area.a as i32);
        let x = area.x as i32 + (area.l as i32 - l) / 2;
        let y = area.y as i32 + (area.a as i32 - a) / 2;
        CreateWindowExW(0, w(CLASSE).as_ptr(), w("EnergyFlow").as_ptr(), WS_OVERLAPPEDWINDOW, x, y, l, a, null_mut(),
            null_mut(), GetModuleHandleW(null()), null())
    };
    if janela.is_null() {
        return Err("a janela não foi criada".into());
    }
    // o balão de notificação exige o tamanho de ícone grande do Windows
    let icone_logo = camada::icone(&logo::imagem(unsafe { GetSystemMetrics(SM_CXICON) }.max(32) as u32));
    let pedidos = Pedidos { ip: real.prefs.ip.clone(), precisa_procurar: real.precisa_procurar(), visivel: true,
        placas: sistema::placas(), esp_ate: real.prefs.esp_ate, ..Pedidos::default() };
    let salvo = serde_json::to_string(&real.prefs).unwrap_or_default();
    let ajudante = criar_camada(0);
    Ok(App { ajudante, menu_aberto: false, atualizador: Atualizador::novo(pasta.clone()), pasta, salvo, real, exemplo: None,
        rede: Rede::comecar(pedidos), relogio, janela, tela: Janela::nova(), fixo: None, quadro: None, sujo: true,
        suja_area: None, proximo_mascote: 0.0, custo: 0.0, rastreando: false, pet: None, avisos: Vec::new(),
        proximo_aviso: 0.0, proximo_segundo: 0.0, placas_em: 0.0, busca: String::new(),
        inicia: sistema::inicia_com_o_windows(), icone_logo, icone_bandeja: null_mut(), chave_icone: None,
        dica: "EnergyFlow".into(), relogio_fino: false, sair: false, encerrado: false })
}
