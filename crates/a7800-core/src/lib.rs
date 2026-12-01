//! Ядро эмулятора Atari 7800.
//!
//! Библиотека не зависит от платформы: ни окна, ни звуковой карты, ни клавиатуры.
//! Всё это подключает "хост" — через трейт [`Host`] или прямыми вызовами.
//!
//! Два способа использования.
//!
//! 1. Вручную (так работает веб-версия: JS сам рисует и играет звук):
//!
//! ```ignore
//! let mut emu = Emulator::new(Config::default());
//! emu.load_cartridge(&rom_bytes)?;
//! loop {
//!     bindings.handle_key("KeyZ", true, emu.input_mut());
//!     emu.run_frame();
//!     draw(emu.frame());              // RGBA, 320x224
//!     play(&emu.take_audio());        // моно f32
//! }
//! ```
//!
//! 2. Через [`Host`] — для нативного окна (winit/SDL/minifb) или тестов:
//!
//! ```ignore
//! emu.run(&mut my_window);            // крутится, пока host.should_quit() == false
//! ```

pub mod bindings;
pub mod cart;
pub mod cpu;
pub mod db;
pub mod input;
pub mod maria;
pub mod palette;
pub mod pokey;
pub mod riot;
pub mod system;
pub mod tia;

pub use bindings::Bindings;
pub use cart::{Cartridge, LoadError, Mapper};
pub use input::{Action, Button, InputState};
pub use maria::{SCREEN_H, SCREEN_W};
pub use palette::Palette;

use cpu::Cpu;
use system::System;

/// Тактов процессора на строку развёртки (NTSC).
pub const CYCLES_PER_LINE: i32 = 114;
/// Строк в кадре (NTSC).
pub const LINES_PER_FRAME: usize = 262;
/// Первая строка, которую рисует MARIA. Подбирается под конкретные игры.
pub const ACTIVE_START: usize = 16;
/// Частота кадров NTSC.
pub const FRAME_RATE: f64 = 59.92;
/// Высота кадра в режиме PAL.
pub const SCREEN_H_PAL: usize = 288;

/// Телевизионный стандарт: определяет число строк, частоту процессора и размер кадра.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Ntsc,
    Pal,
}

impl Region {
    pub fn name(self) -> &'static str {
        match self {
            Region::Ntsc => "NTSC",
            Region::Pal => "PAL",
        }
    }

    /// Строк развёртки в кадре.
    pub fn lines(self) -> usize {
        match self {
            Region::Ntsc => 262,
            Region::Pal => 312,
        }
    }

    /// Тактовая частота процессора, Гц.
    pub fn cpu_hz(self) -> f32 {
        match self {
            Region::Ntsc => system::CPU_HZ,
            Region::Pal => 1_773_447.0,
        }
    }

    /// Сколько строк подряд MARIA читает списки отображения после гашения: 243 в NTSC и 293 в PAL.
    /// Это больше, чем видно на экране: игры ставят флаг DLI в зону *после* видимой области
    /// и используют это прерывание как сигнал конца кадра — без него они зависают или мерцают.
    pub fn dma_lines(self) -> usize {
        match self {
            Region::Ntsc => 243,
            Region::Pal => 293,
        }
    }

    /// Высота видимой части кадра в пикселях.
    pub fn screen_height(self) -> usize {
        match self {
            Region::Ntsc => SCREEN_H,
            Region::Pal => SCREEN_H_PAL,
        }
    }

    /// Частота кадров: 59.92 Гц для NTSC и 49.86 Гц для PAL.
    pub fn frame_rate(self) -> f64 {
        self.cpu_hz() as f64 / (self.lines() as f64 * CYCLES_PER_LINE as f64)
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    /// Частота дискретизации выходного звука.
    pub sample_rate: u32,
    /// Принудительный регион. `None` — определять по заголовку картриджа (по умолчанию NTSC).
    pub region: Option<Region>,
}

impl Default for Config {
    fn default() -> Self {
        Self { sample_rate: 48_000, region: None }
    }
}

/// Готовый кадр: RGBA, 8 бит на канал, построчно.
#[derive(Clone)]
pub struct FrameBuffer {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl FrameBuffer {
    fn new(height: usize) -> Self {
        let mut pixels = vec![0u8; SCREEN_W * height * 4];
        for px in pixels.chunks_exact_mut(4) {
            px[3] = 255;
        }
        Self { width: SCREEN_W, height, pixels }
    }
}

/// Сведения о загруженном картридже.
#[derive(Clone, Debug)]
pub struct CartInfo {
    pub title: String,
    pub mapper: Mapper,
    pub rom_size: usize,
}

/// Всё, что ядро ждёт от платформы: окно, звук и ввод.
///
/// Реализуйте этот трейт для вашего окна (web canvas, winit, SDL …),
/// и [`Emulator::run_frame_with`] сам вызовет нужные методы в нужном порядке.
pub trait Host {
    /// Заполнить состояние контроллеров перед кадром (например, через [`Bindings`]).
    fn poll_input(&mut self, input: &mut InputState);
    /// Показать готовый кадр.
    fn present(&mut self, frame: &FrameBuffer);
    /// Отправить новые звуковые сэмплы (моно, f32, `Config::sample_rate`).
    fn queue_audio(&mut self, samples: &[f32]);
    /// Пора выходить из цикла `Emulator::run`.
    fn should_quit(&self) -> bool {
        false
    }
}

/// Снимок внутреннего состояния — для панели отладки и поиска причин, почему игра не идёт.
#[derive(Clone, Debug)]
pub struct DebugInfo {
    pub frames: u64,
    pub nmi_count: u64,
    pub pc: u16,
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub sp: u8,
    pub p: u8,
    pub maria_enabled: bool,
    pub ctrl: u8,
    pub dpp: u16,
    pub charbase: u8,
    pub background: u8,
    pub inptctrl: u8,
    pub bios_enabled: bool,
    /// Схема банков, размер ROM, RAM и POKEY картриджа.
    pub cart: String,
    /// Текущий банк и последние записи в ROM-пространство.
    pub cart_state: String,
    pub region: Region,
    /// Последние инструкции перед первым неофициальным опкодом / перед JAM: (адрес, опкод).
    pub first_unofficial_trace: Option<Vec<(u16, u8)>>,
    pub jam_trace: Option<Vec<(u16, u8)>>,
    /// Сколько раз выполнен неофициальный опкод и какой был последним: (адрес, опкод).
    pub unofficial_ops: u32,
    pub last_unofficial: Option<(u16, u8)>,
    /// Процессор завис на опкоде JAM: (адрес, опкод).
    pub jam: Option<(u16, u8)>,
    /// Сколько байтов графики MARIA пропустила (режим не реализован) и какой режим: (RM, WM).
    pub unsupported_gfx_bytes: u32,
    pub last_unsupported_mode: Option<(u8, bool)>,
}

/// Тактов MARIA (7.16 МГц) в строке развёртки: 4 на такт процессора.
const LINE_CLOCKS: i32 = CYCLES_PER_LINE * 4;
/// DMA начинается через 7 тактов процессора после начала строки; до этого процессор свободен
/// (по официальному руководству — как раз хватает сменить цвет или CTRL до начала DMA).
const DMA_START_CLOCK: i32 = 7 * 4;
/// Видимые 320 пикселей выводятся в последние 320 тактов MARIA строки, до них — гашение.
const DISPLAY_START_CLOCK: i32 = LINE_CLOCKS - SCREEN_W as i32;

/// Время внутри строки в тактах MARIA.
struct LineClock {
    now: i32,
    /// Остаток тактов MARIA, не составивший целого такта процессора.
    rem: u32,
}

impl LineClock {
    /// Время идёт (процессор остановлен или выполняет инструкцию): продвигаем RIOT и звук.
    fn pass(&mut self, sys: &mut System, clocks: i32) {
        if clocks <= 0 {
            return;
        }
        self.now += clocks;
        self.rem += clocks as u32;
        sys.advance(self.rem / 4);
        self.rem %= 4;
    }

    fn idle_until(&mut self, sys: &mut System, target: i32) {
        if self.now < target {
            let d = target - self.now;
            self.pass(sys, d);
        }
    }
}

/// Выполняет инструкции, пока не дойдёт до `limit` или процессор не встанет на WSYNC.
/// Записи в регистры MARIA вступают в силу после инструкции, а пиксели строки левее луча
/// к этому моменту дорисовываются прежними значениями палитры и CTRL.
fn run_cpu(cpu: &mut Cpu, sys: &mut System, palette: &Palette, clock: &mut LineClock, limit: i32, row: &mut [u8]) {
    while clock.now < limit && !sys.wsync {
        let clocks = cpu.step(sys) as i32 * 4 + sys.take_slow_clocks() as i32;
        clock.pass(sys, clocks);
        if sys.maria.has_pending() {
            // запись происходит на последнем такте инструкции
            let x = (clock.now - DISPLAY_START_CLOCK).clamp(0, SCREEN_W as i32) as usize;
            sys.maria.flush(row, palette, x);
            sys.maria.commit_writes();
        }
    }
}

pub struct Emulator {
    cpu: Cpu,
    sys: System,
    frame: FrameBuffer,
    palette: Palette,
    /// Такты MARIA, на которые последняя инструкция кадра зашла в следующую строку.
    carry: i32,
    clock_rem: u32,
    frames: u64,
    nmi_count: u64,
    region: Region,
    forced_region: Option<Region>,
    /// Строка-приёмник для линий DMA, которые не попадают в видимый кадр.
    scratch: Vec<u8>,
}

impl Emulator {
    pub fn new(config: Config) -> Self {
        let mut emu = Self {
            cpu: Cpu::new(),
            sys: System::new(config.sample_rate),
            frame: FrameBuffer::new(SCREEN_H),
            palette: palette::ntsc(),
            carry: 0,
            clock_rem: 0,
            frames: 0,
            nmi_count: 0,
            region: Region::Ntsc,
            forced_region: config.region,
            scratch: vec![0; SCREEN_W * 4],
        };
        if let Some(r) = config.region {
            emu.apply_region(r);
        }
        emu
    }

    fn apply_region(&mut self, region: Region) {
        self.region = region;
        self.frame = FrameBuffer::new(region.screen_height());
        self.sys.set_cpu_hz(region.cpu_hz());
    }

    pub fn region(&self) -> Region {
        self.region
    }

    /// Принудительно выбирает регион (иначе берётся из заголовка картриджа).
    /// Размер кадра меняется, поэтому после вызова перечитайте `frame().height`.
    pub fn set_region(&mut self, region: Region) {
        self.forced_region = Some(region);
        self.apply_region(region);
    }

    /// Частота кадров текущего региона, Гц.
    pub fn frame_rate(&self) -> f64 {
        self.region.frame_rate()
    }

    /// Загружает картридж (.a78 или "сырой" образ) и перезапускает консоль.
    pub fn load_cartridge(&mut self, data: &[u8]) -> Result<CartInfo, LoadError> {
        let cart = Cartridge::from_bytes(data)?;
        let info = CartInfo { title: cart.title.clone(), mapper: cart.mapper, rom_size: cart.rom_len() };
        let pokey_at = cart.pokey_at.clone();
        let region = self.forced_region.unwrap_or(if cart.pal { Region::Pal } else { Region::Ntsc });
        self.sys.mem.cart = Some(cart);
        self.apply_region(region);
        self.sys.pokey_bases = pokey_at;
        self.reset();
        Ok(info)
    }

    /// Необязательный BIOS (4 или 16 КБ). Сам эмулятор его не содержит.
    pub fn load_bios(&mut self, data: &[u8]) -> Result<(), LoadError> {
        self.sys.mem.set_bios(data)?;
        self.reset();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sys.reset();
        self.cpu.reset(&mut self.sys);
        self.carry = 0;
        self.clock_rem = 0;
    }

    pub fn is_ready(&self) -> bool {
        self.sys.mem.cart.is_some()
    }

    pub fn set_palette(&mut self, palette: Palette) {
        self.palette = palette;
    }

    pub fn frame(&self) -> &FrameBuffer {
        &self.frame
    }

    pub fn frames_emulated(&self) -> u64 {
        self.frames
    }

    /// Что за картридж загружен: схема банков, размер, RAM, POKEY.
    pub fn cart_description(&self) -> String {
        self.sys.mem.cart.as_ref().map_or_else(|| "нет".to_string(), |c| c.describe())
    }

    pub fn debug_info(&self) -> DebugInfo {
        let m = &self.sys.maria;
        DebugInfo {
            frames: self.frames,
            nmi_count: self.nmi_count,
            pc: self.cpu.pc,
            a: self.cpu.a,
            x: self.cpu.x,
            y: self.cpu.y,
            sp: self.cpu.sp,
            p: self.cpu.p,
            maria_enabled: m.enabled,
            ctrl: m.reg(0x3C),
            dpp: ((m.reg(0x2C) as u16) << 8) | m.reg(0x30) as u16,
            charbase: m.reg(0x34),
            background: m.reg(0x20),
            inptctrl: self.sys.inptctrl(),
            bios_enabled: self.sys.mem.bios_enabled,
            cart: self.cart_description(),
            cart_state: self.sys.mem.cart.as_ref().map_or_else(String::new, |c| c.state()),
            region: self.region,
            first_unofficial_trace: self.cpu.first_unofficial_trace.clone(),
            jam_trace: self.cpu.jam_trace.clone(),
            unofficial_ops: self.cpu.unofficial_count,
            last_unofficial: self.cpu.last_unofficial,
            jam: self.cpu.jam,
            unsupported_gfx_bytes: m.unsupported_bytes,
            last_unsupported_mode: m.last_unsupported,
        }
    }

    pub fn input_mut(&mut self) -> &mut InputState {
        &mut self.sys.input
    }

    /// Удобная обёртка: применяет клавишу через привязки. `true`, если клавиша привязана.
    pub fn handle_key(&mut self, bindings: &Bindings, key: &str, pressed: bool) -> bool {
        bindings.handle_key(key, pressed, &mut self.sys.input)
    }

    /// Забирает накопленные звуковые сэмплы.
    pub fn take_audio(&mut self) -> Vec<f32> {
        self.sys.take_audio()
    }

    /// Эмулирует один кадр (262 строки).
    pub fn run_frame(&mut self) {
        if !self.is_ready() {
            return;
        }
        self.sys.sync_ports();

        let lines = self.region.lines();
        let height = self.frame.height;
        let dma_lines = self.region.dma_lines();
        let (cpu, sys, palette) = (&mut self.cpu, &mut self.sys, &self.palette);
        let mut clock = LineClock { now: self.carry, rem: self.clock_rem };

        for line in 0..lines {
            let active = (ACTIVE_START..ACTIVE_START + dma_lines).contains(&line);
            sys.maria.vblank = !active;
            if line == ACTIVE_START {
                sys.maria.start_frame();
            }
            sys.maria.begin_line();
            sys.wsync = false;

            let y = line.wrapping_sub(ACTIVE_START);
            let row: &mut [u8] = if active && y < height {
                let off = y * SCREEN_W * 4;
                &mut self.frame.pixels[off..off + SCREEN_W * 4]
            } else {
                &mut self.scratch[..]
            };

            // 1) первые 7 тактов процессора строки MARIA ещё не вмешивается
            run_cpu(cpu, sys, palette, &mut clock, DMA_START_CLOCK, row);
            clock.idle_until(sys, DMA_START_CLOCK);

            // 2) DMA: процессор остановлен, MARIA строит буфер следующей строки;
            //    прерывание DLI приходит сразу после него
            let mut nmi = false;
            if active {
                let info = sys.maria.dma_line(&sys.mem);
                clock.pass(sys, info.dma_clocks as i32);
                nmi = info.nmi;
            }
            if nmi {
                self.nmi_count += 1;
                let cycles = cpu.nmi(sys) as i32;
                clock.pass(sys, cycles * 4);
            }

            // 3) остаток строки; WSYNC отдаёт его целиком
            run_cpu(cpu, sys, palette, &mut clock, LINE_CLOCKS, row);
            clock.idle_until(sys, LINE_CLOCKS);
            if active {
                sys.maria.finish_line(row, palette);
            }
            clock.now -= LINE_CLOCKS;
        }

        self.carry = clock.now;
        self.clock_rem = clock.rem;
        self.frames += 1;
    }

    /// Один кадр через хост: опрос ввода → эмуляция → показ кадра → звук.
    pub fn run_frame_with<H: Host + ?Sized>(&mut self, host: &mut H) {
        host.poll_input(&mut self.sys.input);
        self.run_frame();
        host.present(&self.frame);
        let audio = self.take_audio();
        host.queue_audio(&audio);
    }

    /// Крутит кадры, пока хост не попросит выйти. Темп задаёт хост
    /// (например, блокируясь в `present` до вертикальной синхронизации).
    pub fn run<H: Host + ?Sized>(&mut self, host: &mut H) {
        while !host.should_quit() {
            self.run_frame_with(host);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ROM на 16 КБ: векторы ведут в бесконечный цикл `JMP $C000`.
    fn spin_rom() -> Vec<u8> {
        let mut rom = vec![0xEAu8; 0x4000];
        rom[0] = 0x4C; // JMP $C000
        rom[1] = 0x00;
        rom[2] = 0xC0;
        rom[0x3FFC] = 0x00; // RESET -> $C000
        rom[0x3FFD] = 0xC0;
        rom
    }

    #[test]
    fn runs_frames_and_produces_audio() {
        let mut emu = Emulator::new(Config::default());
        emu.load_cartridge(&spin_rom()).unwrap();
        emu.run_frame();
        emu.run_frame();
        assert_eq!(emu.frames_emulated(), 2);
        assert!(!emu.take_audio().is_empty());
        assert_eq!(emu.frame().pixels.len(), SCREEN_W * SCREEN_H * 4);
    }

    /// Крошечный ROM, который включает MARIA и рисует зелёную полосу:
    /// 14 зон по 16 строк, у первой флаг DLI (его обработчик увеличивает $1800).
    fn tile_rom() -> Vec<u8> {
        fn put(rom: &mut [u8], addr: usize, bytes: &[u8]) {
            rom[addr - 0xC000..addr - 0xC000 + bytes.len()].copy_from_slice(bytes);
        }
        let (dll, dl, gfx, nmi) = (0xE000usize, 0xE100usize, 0xD000usize, 0xC100usize);
        let mut rom = vec![0xEAu8; 0x4000];

        let code = [
            0x78, 0xD8, 0xA2, 0xFF, 0x9A, // SEI CLD LDX #$FF TXS
            0xA9, 0x07, 0x85, 0x01, // INPTCTRL = 7
            0xA9, 0x92, 0x85, 0x20, // фон
            0xA9, 0xCA, 0x85, 0x23, // P0C3
            0xA9, (dll >> 8) as u8, 0x85, 0x2C, // DPPH
            0xA9, (dll & 0xFF) as u8, 0x85, 0x30, // DPPL
            0xA9, 0x40, 0x85, 0x3C, // CTRL: DMA включён
        ];
        put(&mut rom, 0xC000, &code);
        let spin = 0xC000 + code.len();
        put(&mut rom, spin, &[0x4C, (spin & 0xFF) as u8, (spin >> 8) as u8]);
        put(&mut rom, nmi, &[0xEE, 0x00, 0x18, 0x40]); // INC $1800 ; RTI

        for z in 0..15 {
            let flags = if z == 0 { 0x8F } else { 0x0F };
            // последняя зона указывает на пустой список отображения
            let list = if z == 14 { dl + 0x40 } else { dl };
            put(&mut rom, dll + z * 3, &[flags, (list >> 8) as u8, (list & 0xFF) as u8]);
        }
        put(&mut rom, dll + 15 * 3, &[0u8; 15]); // хвост списка: записи без DLI (окно DMA — 243 строки)
        put(&mut rom, dl + 0x40, &[0, 0]); // пустой список
        // 4-байтовый заголовок: палитра 0, 4 байта графики, x = 20; затем конец списка
        put(&mut rom, dl, &[0x00, 0x1C, (gfx >> 8) as u8, 20, 0x00, 0x00]);
        for r in 0..16 {
            put(&mut rom, gfx + r * 256, &[0xFF; 4]); // все точки — цвет 3
        }
        put(
            &mut rom,
            0xFFFA,
            &[(nmi & 0xFF) as u8, (nmi >> 8) as u8, 0x00, 0xC0, (nmi & 0xFF) as u8, (nmi >> 8) as u8],
        );
        rom
    }

    fn px(emu: &Emulator, x: usize, y: usize) -> [u8; 3] {
        let i = (y * SCREEN_W + x) * 4;
        let p = &emu.frame().pixels;
        [p[i], p[i + 1], p[i + 2]]
    }

    #[test]
    fn maria_draws_display_list_and_fires_dli() {
        let pal = palette::ntsc();
        let mut emu = Emulator::new(Config::default());
        emu.load_cartridge(&tile_rom()).unwrap();
        for _ in 0..3 {
            emu.run_frame();
        }

        // фон и полоса (x = 20 * 2 .. 20 * 2 + 32), с первой по последнюю строку
        assert_eq!(px(&emu, 10, 5), pal[0x92]);
        // линейный буфер двойной: первая строка кадра пустая, картинка отстаёт от DMA на строку
        assert_eq!(px(&emu, 50, 0), pal[0x92]);
        assert_eq!(px(&emu, 50, 1), pal[0xCA]);
        assert_eq!(px(&emu, 71, 224), pal[0xCA]);
        assert_eq!(px(&emu, 50, 225), pal[0x92]);
        assert_eq!(px(&emu, 72, 100), pal[0x92]);
        assert_eq!(px(&emu, 50, 239), pal[0x92]); // пустая последняя зона — только фон

        // по одному DLI на кадр
        let d = emu.debug_info();
        assert_eq!(d.nmi_count, 3);
        assert_eq!(emu.sys.mem.peek(0x1800), 3);
        assert_eq!(d.unofficial_ops, 0);
        assert_eq!(d.unsupported_gfx_bytes, 0);
        assert!(d.maria_enabled);
    }

    /// Каждую строку: WSYNC, фон = $92, 56 тактов NOP, фон = $1E. Запись во второй раз приходится на
    /// 66-й такт строки (264-й такт MARIA), то есть на пиксель 264 - 136 = 128.
    #[test]
    fn background_write_in_the_middle_of_a_line_splits_that_line() {
        let pal = palette::ntsc();
        let mut rom = vec![0xEAu8; 0x4000];
        let mut code = vec![0x78, 0xD8, 0xA2, 0xFF, 0x9A]; // SEI CLD LDX #$FF TXS
        code.extend([0x85, 0x24, 0xA9, 0x92, 0x85, 0x20]); // L: STA WSYNC ; BACKGRND = $92
        for _ in 0..28 {
            code.push(0xEA); // 28 × NOP = 56 тактов
        }
        code.extend([0xA9, 0x1E, 0x85, 0x20, 0x4C, 0x05, 0xC0]); // BACKGRND = $1E ; JMP L
        rom[..code.len()].copy_from_slice(&code);
        rom[0x3FFA..].copy_from_slice(&[0x00, 0xC0, 0x00, 0xC0, 0x00, 0xC0]);

        let mut emu = Emulator::new(Config::default());
        emu.load_cartridge(&rom).unwrap();
        for _ in 0..3 {
            emu.run_frame();
        }
        for y in [40usize, 41, 100, 200] {
            assert_eq!(px(&emu, 10, y), pal[0x92], "строка {y}: слева старый фон");
            assert_eq!(px(&emu, 310, y), pal[0x1E], "строка {y}: справа новый фон");
            let split = (0..SCREEN_W).find(|&x| px(&emu, x, y) != pal[0x92]).unwrap();
            assert!((120..=136).contains(&split), "строка {y}: граница на x = {split}");
        }
    }

    /// Запись, сделанная в первые 7 тактов строки (до начала DMA и до видимой части),
    /// действует на всю эту же строку, а не на следующую.
    #[test]
    fn background_write_at_the_start_of_a_line_applies_to_the_whole_line() {
        let pal = palette::ntsc();
        let mut rom = vec![0xEAu8; 0x4000];
        // L: STA WSYNC ; LDA #$1E ; STA BACKGRND ; STA WSYNC ; LDA #$92 ; STA BACKGRND ; JMP L
        let code = [
            0x78, 0xD8, 0xA2, 0xFF, 0x9A, 0x85, 0x24, 0xA9, 0x1E, 0x85, 0x20, 0x85, 0x24, 0xA9, 0x92, 0x85, 0x20,
            0x4C, 0x05, 0xC0,
        ];
        rom[..code.len()].copy_from_slice(&code);
        rom[0x3FFA..].copy_from_slice(&[0x00, 0xC0, 0x00, 0xC0, 0x00, 0xC0]);

        let mut emu = Emulator::new(Config::default());
        emu.load_cartridge(&rom).unwrap();
        for _ in 0..3 {
            emu.run_frame();
        }
        // строки целиком одного цвета и чередуются
        for y in 60..70usize {
            let left = px(&emu, 0, y);
            assert_eq!(left, px(&emu, 319, y), "строка {y} должна быть одного цвета");
            assert!(left == pal[0x1E] || left == pal[0x92]);
            assert_ne!(left, px(&emu, 0, y + 1), "соседние строки должны отличаться");
        }
    }

    /// 128 КБ без заголовка: SuperGame, код в последнем банке.
    #[test]
    fn raw_128k_rom_runs_from_last_bank() {
        let mut rom = vec![0xEAu8; 0x20000];
        rom[0x1C000..0x1C003].copy_from_slice(&[0x4C, 0x00, 0xC0]); // $C000: JMP $C000
        rom[0x1FFFA..0x20000].copy_from_slice(&[0x00, 0xC1, 0x00, 0xC0, 0x00, 0xC1]);
        let mut emu = Emulator::new(Config::default());
        emu.load_cartridge(&rom).unwrap();
        emu.run_frame();
        emu.run_frame();
        let d = emu.debug_info();
        assert_eq!(d.pc, 0xC000);
        assert!(d.cart.contains("SuperGame") && d.cart.contains("128"), "{}", d.cart);
    }

    /// Регрессия: Galaga ставит DLI в зону после 241-й строки. Окно DMA в 240 строк до неё не доходило,
    /// и игра ждала NMI вечно.
    #[test]
    fn dli_after_241_lines_still_fires() {
        fn put(rom: &mut [u8], addr: usize, bytes: &[u8]) {
            rom[addr - 0xC000..addr - 0xC000 + bytes.len()].copy_from_slice(bytes);
        }
        let mut rom = vec![0xEAu8; 0x4000];
        let code = [
            0x78, 0xD8, 0xA2, 0xFF, 0x9A, // SEI CLD LDX #$FF TXS
            0xA9, 0x07, 0x85, 0x01, // INPTCTRL = 7
            0xA9, 0xE0, 0x85, 0x2C, // DPPH
            0xA9, 0x00, 0x85, 0x30, // DPPL
            0xA9, 0x40, 0x85, 0x3C, // CTRL: DMA включён
        ];
        put(&mut rom, 0xC000, &code);
        let spin = 0xC000 + code.len();
        put(&mut rom, spin, &[0x4C, (spin & 0xFF) as u8, (spin >> 8) as u8]);
        put(&mut rom, 0xC100, &[0x40]); // обработчик NMI: RTI
        // 15 зон по 16 строк + одна зона из 1 строки = 241 строка, затем зона с DLI
        for z in 0..16 {
            let flags = if z == 15 { 0x00 } else { 0x0F };
            put(&mut rom, 0xE000 + z * 3, &[flags, 0xE1, 0x00]);
        }
        put(&mut rom, 0xE000 + 16 * 3, &[0x80, 0xE1, 0x00]);
        put(&mut rom, 0xE000 + 17 * 3, &[0u8; 12]);
        put(&mut rom, 0xE100, &[0, 0]);
        put(&mut rom, 0xFFFA, &[0x00, 0xC1, 0x00, 0xC0, 0x00, 0xC1]);

        let mut emu = Emulator::new(Config::default());
        emu.load_cartridge(&rom).unwrap();
        for _ in 0..3 {
            emu.run_frame();
        }
        assert_eq!(emu.debug_info().nmi_count, 3);
    }

    /// ROM в формате .a78 с заголовком, где байт 57 = 1 (PAL).
    #[test]
    fn pal_header_switches_region() {
        let rom = spin_rom();
        let mut data = vec![0u8; 128];
        data[1..10].copy_from_slice(b"ATARI7800");
        data[49..53].copy_from_slice(&(rom.len() as u32).to_be_bytes());
        data[57] = 1;
        data.extend(&rom);

        let mut emu = Emulator::new(Config::default());
        emu.load_cartridge(&data).unwrap();
        assert_eq!(emu.region(), Region::Pal);
        assert_eq!(emu.frame().height, SCREEN_H_PAL);
        assert!((emu.frame_rate() - 49.86).abs() < 0.05);

        emu.run_frame();
        let n = emu.take_audio().len();
        assert!((955..970).contains(&n), "за кадр PAL получено {n} сэмплов");

        // обычный картридж без заголовка — снова NTSC
        emu.load_cartridge(&rom).unwrap();
        assert_eq!(emu.region(), Region::Ntsc);
        assert_eq!(emu.frame().height, SCREEN_H);
    }

    #[test]
    fn host_receives_frame_and_audio() {
        struct Probe {
            frames: u32,
            samples: usize,
        }
        impl Host for Probe {
            fn poll_input(&mut self, _: &mut InputState) {}
            fn present(&mut self, f: &FrameBuffer) {
                assert_eq!(f.width, SCREEN_W);
                self.frames += 1;
            }
            fn queue_audio(&mut self, s: &[f32]) {
                self.samples += s.len();
            }
            fn should_quit(&self) -> bool {
                self.frames >= 3
            }
        }
        let mut emu = Emulator::new(Config::default());
        emu.load_cartridge(&spin_rom()).unwrap();
        let mut host = Probe { frames: 0, samples: 0 };
        emu.run(&mut host);
        assert_eq!(host.frames, 3);
        assert!(host.samples > 0);
    }
}
