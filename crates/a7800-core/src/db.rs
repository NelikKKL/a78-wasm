//! Известные картриджи: CRC32 образа (без заголовка .a78) → схема банков, RAM, POKEY, регион.
//!
//! Таблица построена по списку программ MAME для Atari 7800 (hash/a7800.xml, лицензия CC0-1.0).
//! Нужна образам без заголовка: они не сообщают ни о RAM, ни о POKEY, ни о регионе, и угадывать
//! приходилось по размеру и коду. Записи, где у MAME образ разбит на несколько микросхем
//! (Crossbow, Karateka, Galaga PAL …), сюда не попали: у цельного файла другой CRC.
//!
//! Не редактируйте таблицу вручную — она сгенерирована скриптом.

use crate::cart::Mapper;

/// Что известно о картридже.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Known {
    pub title: &'static str,
    pub mapper: Mapper,
    /// RAM на $4000 в килобайтах: 0 — нет, 8 — зеркальная (A8 не подключён), 16 — обычная.
    pub ram_kb: u8,
    /// Адрес POKEY ($4000 или $0450); 0 — нет.
    pub pokey: u16,
    pub pal: bool,
    /// Нужен световой пистолет.
    pub gun: bool,
}

const fn k(title: &'static str, mapper: Mapper, ram_kb: u8, pokey: u16, pal: bool, gun: bool) -> Known {
    Known { title, mapper, ram_kb, pokey, pal, gun }
}

const fn make_crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut j = 0;
        while j < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            j += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

static CRC_TABLE: [u32; 256] = make_crc_table();

/// Обычный CRC-32 (тот же, что у zip и у списков MAME).
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c = CRC_TABLE[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

/// Ищет картридж по CRC32 образа.
pub fn lookup_crc(crc: u32) -> Option<Known> {
    TABLE.binary_search_by_key(&crc, |e| e.0).ok().map(|i| TABLE[i].1)
}

/// Ищет картридж по содержимому образа (без заголовка).
pub fn lookup(rom: &[u8]) -> Option<Known> {
    lookup_crc(crc32(rom))
}

use Mapper::{Absolute as Ab, Activision as Ac, Linear as Li, SuperGame as Sg, SuperGame9 as S9};

/// Отсортировано по CRC32 (нужно для двоичного поиска).
static TABLE: &[(u32, Known)] = &[
    (0x0198aed4, k("Jr. Pac-Man (NTSC)", Li, 0, 0x0000, false, false)),
    (0x020efe25, k("Centipede (NTSC)", Li, 0, 0x0000, false, false)),
    (0x056c6d48, k("Ruptus", Li, 0, 0x0000, false, false)),
    (0x05a2b94c, k("Ace of Aces (NTSC)", Sg, 0, 0x0000, false, false)),
    (0x065f3873, k("Mat Mania Challenge (PAL)", Sg, 0, 0x0000, true, false)),
    (0x0818d8cd, k("Jinks (NTSC)", Sg, 8, 0x0000, false, false)),
    (0x08eb2b5a, k("Armor Attack II", Li, 0, 0x0000, false, false)),
    (0x0e6a8443, k("Space Duel (PAL)", Li, 0, 0x0000, true, false)),
    (0x0f2f66f8, k("GATO (NTSC, prototype, 198712xx)", Li, 0, 0x0000, false, false)),
    (0x0f87fd7b, k("Tower Toppler (PAL)", Sg, 8, 0x0000, true, false)),
    (0x13b68650, k("Super Skateboardin' (NTSC)", Li, 0, 0x0000, false, false)),
    (0x15de2327, k("GATO (NTSC, prototype, 19870727)", Li, 0, 0x0000, false, false)),
    (0x16b54d5b, k("Title Match Pro Wrestling (PAL)", Li, 0, 0x0000, true, false)),
    (0x177fc850, k("Meltdown (PAL)", Sg, 0, 0x0000, true, true)),
    (0x187ec84e, k("Midnight Mutants (NTSC)", Sg, 0, 0x0000, false, false)),
    (0x1a0a3eb3, k("Galaga (NTSC)", Li, 0, 0x0000, false, false)),
    (0x1a6b1e88, k("Meteor Shower (NTSC)", Li, 0, 0x0000, false, false)),
    (0x1b3dd167, k("Pac-Pollux (NTSC)", Li, 0, 0x0000, false, false)),
    (0x1e219482, k("Motor Psycho (NTSC)", Sg, 0, 0x0000, false, false)),
    (0x1e4593db, k("Aerial", Li, 0, 0x0000, false, false)),
    (0x1e85a87f, k("Moon Cresta (NTSC)", Li, 0, 0x0000, false, false)),
    (0x20c5db80, k("Ace of Aces (PAL)", Sg, 0, 0x0000, true, false)),
    (0x224b93d4, k("Froggie", Li, 0, 0x4000, false, false)),
    (0x297899bb, k("Kung-Fu Master (NTSC)", Li, 0, 0x0000, false, false)),
    (0x2a0a93be, k("Fatal Run (PAL)", Sg, 0, 0x0000, true, false)),
    (0x2a0d1e6b, k("Hopman", Li, 0, 0x0000, false, false)),
    (0x2b5382b7, k("Ninja Golf (PAL)", Sg, 0, 0x0000, true, false)),
    (0x2c430bce, k("Joust (NTSC)", Li, 0, 0x0000, false, false)),
    (0x2c67fea7, k("Donkey Kong (NTSC, demo, XM enhanced, V1.2, for ProSystem Emulator)", S9, 0, 0x0000, false, false)),
    (0x2f211f7f, k("Plutos (prototype)", Sg, 16, 0x0000, false, false)),
    (0x30d641ff, k("Santa Simon (NTSC)", Li, 0, 0x0000, false, false)),
    (0x3124b41c, k("b*nQ (NTSC)", Li, 0, 0x0000, false, false)),
    (0x33f8a8f6, k("Centipede (PAL)", Li, 0, 0x0000, true, false)),
    (0x366777f1, k("Dark Chambers (NTSC)", Sg, 0, 0x0000, false, false)),
    (0x372ae19b, k("Desert Falcon (NTSC)", Li, 0, 0x0000, false, false)),
    (0x3796705f, k("GATO (NTSC, prototype, 198711xx)", Li, 0, 0x0000, false, false)),
    (0x38bb45ba, k("Motor Psycho (PAL)", Sg, 0, 0x0000, true, false)),
    (0x39296da2, k("Worm!", Li, 0, 0x0000, false, false)),
    (0x3a935531, k("K.C. Munchkin!", Li, 0, 0x0000, false, false)),
    (0x3b1f2f47, k("Impossible Mission (NTSC)", Sg, 8, 0x0000, false, false)),
    (0x3cec4be8, k("Mean 18 (PAL)", Sg, 0, 0x0000, true, false)),
    (0x3fbe74ce, k("7800 Dev. Card", Li, 0, 0x4000, false, false)),
    (0x40b629a1, k("GATO (NTSC, prototype, 19870611)", Li, 0, 0x0000, false, false)),
    (0x415a28ad, k("Super Pac-Man (NTSC)", Li, 0, 0x0000, false, false)),
    (0x419bff61, k("Choplifter! (NTSC)", Li, 0, 0x0000, false, false)),
    (0x435a9a89, k("Xevious (PAL)", Li, 0, 0x0000, true, false)),
    (0x4407ba04, k("Tower Toppler (NTSC)", Sg, 8, 0x0000, false, false)),
    (0x45cca116, k("Guntus", Li, 0, 0x0000, false, false)),
    (0x46dd9662, k("Scrapyard Dog (PAL)", Sg, 0, 0x0000, true, false)),
    (0x47340df9, k("Sentinel (PAL)", Sg, 0, 0x0000, true, true)),
    (0x47be8090, k("Mazy", Li, 0, 0x0000, false, false)),
    (0x499de304, k("Mazy 2", Li, 0, 0x0000, false, false)),
    (0x4a8f2171, k("Meltdown (NTSC)", Sg, 0, 0x0000, false, true)),
    (0x4baeac35, k("Ultra Pac-Man (NTSC)", Li, 0, 0x0000, false, false)),
    (0x4d634bf5, k("Double Dragon (PAL)", Ac, 0, 0x0000, true, false)),
    (0x4e3b9e64, k("Planet Smashers (NTSC)", Sg, 0, 0x0000, false, false)),
    (0x5049e4be, k("Crazy Otto (NTSC, Ms. Pac-Man hack)", Li, 0, 0x0000, false, false)),
    (0x50cb13f3, k("Dig Dug (NTSC)", Li, 0, 0x0000, false, false)),
    (0x50fd19cb, k("Crack'ed (PAL)", Sg, 0, 0x0000, true, false)),
    (0x513cb9ee, k("Tomcat - The F-14 Fighter Simulator (NTSC)", Li, 0, 0x0000, false, false)),
    (0x553ea894, k("Pac-Man Collection! (NTSC)", Li, 0, 0x0000, false, false)),
    (0x56239d62, k("Asteroids Deluxe (NTSC)", Li, 0, 0x0000, false, false)),
    (0x5637c44a, k("Crazy Otto (PAL, Ms. Pac-Man hack)", Li, 0, 0x0000, true, false)),
    (0x56ac5864, k("FailSafe (PAL)", Li, 0, 0x0000, true, false)),
    (0x59677a47, k("Cracky", Li, 0, 0x0000, false, false)),
    (0x5999a36e, k("Hat Trick (NTSC)", Li, 0, 0x0000, false, false)),
    (0x5cc8c34f, k("Scrapyard Dog (NTSC)", Sg, 0, 0x0000, false, false)),
    (0x5d3babdc, k("Mieyen", Li, 0, 0x0000, false, false)),
    (0x5fd9a141, k("Xenophobe (NTSC)", Sg, 0, 0x0000, false, false)),
    (0x63d1c7c1, k("F-18 Hornet (NTSC)", Ab, 0, 0x0000, false, false)),
    (0x64d9c4be, k("Fight Night (PAL)", Sg, 0, 0x0000, true, false)),
    (0x6510b674, k("Donkey Kong (PAL, demo, XM enhanced, V1.2, for ProSystem Emulator)", S9, 0, 0x0000, true, false)),
    (0x65ae616e, k("Sirius (prototype)", Sg, 16, 0x0000, false, false)),
    (0x65c6df3f, k("Summer Games (NTSC)", Sg, 16, 0x0000, false, false)),
    (0x67c8af57, k("Star Wars 7800 (NTSC, hack)", Li, 0, 0x0000, false, false)),
    (0x67ebf1ed, k("FailSafe (NTSC)", Li, 0, 0x0000, false, false)),
    (0x68d48fdc, k("Baseball (PAL)", Li, 0, 0x0000, true, false)),
    (0x6a19f0fe, k("Alien Brigade (PAL)", S9, 0, 0x0000, true, true)),
    (0x6b27ea2c, k("Super Huey (PAL)", Li, 0, 0x0000, true, false)),
    (0x6c8d9e68, k("Karateka (PAL)", Sg, 0, 0x0000, true, false)),
    (0x6e170055, k("Donkey Kong (NTSC, demo, XM enhanced, older)", S9, 0, 0x0000, false, false)),
    (0x715e1a2f, k("GATO (NTSC, prototype, 198801xx)", Li, 0, 0x0000, false, false)),
    (0x716476ed, k("Svellas", Li, 0, 0x0000, false, false)),
    (0x71846500, k("Super Huey (NTSC)", Li, 0, 0x0000, false, false)),
    (0x720ebc74, k("Fight Night (NTSC)", Sg, 0, 0x0000, false, false)),
    (0x729dd769, k("7800 Pro System Diagnostic Test (prototype)", Li, 0, 0x0000, false, false)),
    (0x72bd4bfd, k("Donkey Kong (NTSC)", Li, 0, 0x0000, false, false)),
    (0x7419e768, k("Cacorm", Li, 0, 0x0000, false, false)),
    (0x74517c71, k("Pac-Man Collection! (PAL)", Li, 0, 0x0000, true, false)),
    (0x75fc124f, k("Xevious (NTSC)", Li, 0, 0x0000, false, false)),
    (0x7873b949, k("Beef Drop (NTSC, added POKEY Chip)", Li, 0, 0x4000, false, false)),
    (0x795bd49f, k("Mario Bros. (NTSC)", Li, 0, 0x0000, false, false)),
    (0x7a4d622c, k("Read RIOT", Li, 0, 0x0000, false, false)),
    (0x7a628295, k("One On One (PAL)", Li, 0, 0x0000, true, false)),
    (0x7b3dfd62, k("Bootskell", Li, 0, 0x0000, false, false)),
    (0x7c211612, k("Commando (PAL)", Sg, 0, 0x4000, true, false)),
    (0x7ca6d521, k("Midnight Mutants (PAL)", Sg, 0, 0x0000, true, false)),
    (0x7ea09c07, k("Donkey Kong (PAL)", Li, 0, 0x0000, true, false)),
    (0x80ac3695, k("Moon Cresta (PAL)", Li, 0, 0x0000, true, false)),
    (0x8421033a, k("Ms. Pac-Man (PAL)", Li, 0, 0x0000, true, false)),
    (0x8560a801, k("Hangly-Man (NTSC)", Li, 0, 0x0000, false, false)),
    (0x8678f1c0, k("Star Wars 7800 (PAL, hack)", Li, 0, 0x0000, true, false)),
    (0x885c29af, k("Cavit", Li, 0, 0x0000, false, false)),
    (0x8981b531, k("Winter Games (NTSC)", Sg, 16, 0x0000, false, false)),
    (0x8a6c1f15, k("Ikari Warriors (NTSC)", Sg, 0, 0x0000, false, false)),
    (0x8aacf980, k("Donkey Kong Jr. (NTSC)", Li, 0, 0x0000, false, false)),
    (0x8b06bb4b, k("Donkey Kong (NTSC, demo, XM enhanced, V1.2)", S9, 0, 0x0000, false, false)),
    (0x8f167ba9, k("Super Skateboardin' (PAL)", Li, 0, 0x0000, true, false)),
    (0x90d7aad3, k("Space Invader (PAL)", Li, 0, 0x0000, true, false)),
    (0x9207ed3b, k("Jinks (PAL)", Sg, 8, 0x0000, true, false)),
    (0x930b30df, k("Water Ski (NTSC)", Sg, 0, 0x0000, false, false)),
    (0x938b753e, k("Hat Trick (PAL)", Li, 0, 0x0000, true, false)),
    (0x95dc7e96, k("Planet Smashers (PAL)", Sg, 0, 0x0000, true, false)),
    (0x993046ed, k("Neuras", Li, 0, 0x0000, false, false)),
    (0x994af6e0, k("Impossible Mission (PAL)", Sg, 8, 0x0000, true, false)),
    (0x9a74fbf2, k("Rescue on Fractalus (NTSC, prototype)", Li, 8, 0x0000, false, false)),
    (0x9b3be616, k("Joust (PAL)", Li, 0, 0x0000, true, false)),
    (0x9c3086eb, k("Space Invader (NTSC)", Li, 0, 0x0000, false, false)),
    (0x9f6c0600, k("Donkey Kong (PAL, demo, XM enhanced, V1.2)", S9, 0, 0x0000, true, false)),
    (0x9fa0fbda, k("GATO (NTSC, prototype, 19870623)", Li, 0, 0x0000, false, false)),
    (0xa0a0da0c, k("Impetus", Li, 0, 0x0000, false, false)),
    (0xa1eaa7c1, k("7800 Pro System Diagnostic Test (v1.0)", Li, 0, 0x0000, false, false)),
    (0xa4199a30, k("Battlot", Li, 0, 0x0000, false, false)),
    (0xa4265d4b, k("Basketbrawl (PAL)", Sg, 0, 0x0000, true, false)),
    (0xa44df354, k("Fatal Run (NTSC)", Sg, 0, 0x0000, false, false)),
    (0xa4c4808b, k("Ballblazer (NTSC)", Li, 0, 0x4000, false, false)),
    (0xa56ff7ea, k("Desert Falcon (PAL)", Li, 0, 0x0000, true, false)),
    (0xa5e75537, k("Pit Fighter (prototype)", Sg, 0, 0x0000, false, false)),
    (0xa85fb962, k("Pole Position II (NTSC)", Li, 0, 0x0000, false, false)),
    (0xaae12695, k("Touchdown Football (NTSC)", Sg, 0, 0x0000, false, false)),
    (0xab65a41d, k("Rip-Off (NTSC)", Li, 0, 0x0000, false, false)),
    (0xab72ea89, k("Asteroids Deluxe (PAL)", Li, 0, 0x0000, true, false)),
    (0xaba91829, k("Mat Mania Challenge (NTSC)", Sg, 0, 0x0000, false, false)),
    (0xad176c55, k("Yewdow", Li, 0, 0x0000, false, false)),
    (0xaff85565, k("Ballblazer (PAL)", Li, 0, 0x4000, true, false)),
    (0xb01205bf, k("Tomcat - The F-14 Fighter Simulator (PAL)", Li, 0, 0x0000, true, false)),
    (0xb05cf8d2, k("GATO (NTSC, prototype, 19870523)", Li, 0, 0x0000, false, false)),
    (0xb1508030, k("RealSports Baseball (NTSC)", Sg, 0, 0x0000, false, false)),
    (0xb1c8d47d, k("Rip-Off (PAL)", Li, 0, 0x0000, true, false)),
    (0xb223e461, k("Osotos", Li, 0, 0x0000, false, false)),
    (0xb367966e, k("Donkey Kong Jr. (PAL)", Li, 0, 0x0000, true, false)),
    (0xb4557dd7, k("Ms. Pac-Attack (NTSC)", Li, 0, 0x0000, false, false)),
    (0xb89e3605, k("Awass", Li, 0, 0x0000, false, false)),
    (0xbc23c57b, k("Title Match Pro Wrestling (NTSC)", Li, 0, 0x0000, false, false)),
    (0xbfce8dee, k("AntiAir", Li, 0, 0x0000, false, false)),
    (0xc1531fc4, k("Kung-Fu Master (PAL)", Li, 0, 0x0000, true, false)),
    (0xc4b61d17, k("Impossible Mission (NTSC, bug-fix)", Sg, 8, 0x0000, false, false)),
    (0xc5149ef4, k("Desert Falcon (NTSC, alternate)", Li, 0, 0x0000, false, false)),
    (0xc64549ec, k("Food Fight (PAL)", Li, 0, 0x0000, true, false)),
    (0xc8849d36, k("Alien Brigade (NTSC)", S9, 0, 0x0000, false, true)),
    (0xc8b9d7b5, k("Basketbrawl (NTSC)", Sg, 0, 0x0000, false, false)),
    (0xc93a563e, k("Dark Chambers (PAL)", Sg, 0, 0x0000, true, false)),
    (0xcb22305d, k("Robotron: 2084 (NTSC)", Li, 0, 0x0000, false, false)),
    (0xcb48e8dc, k("Ninja Golf (NTSC)", Sg, 0, 0x0000, false, false)),
    (0xcb621cdc, k("Ikari Warriors (PAL)", Sg, 0, 0x0000, true, false)),
    (0xccdc2dbf, k("Wasp!", Li, 0, 0x0000, false, false)),
    (0xcd1a98c5, k("Commando (NTSC)", Sg, 0, 0x4000, false, false)),
    (0xcf0e44f1, k("Xenophobe (PAL)", Sg, 0, 0x0000, true, false)),
    (0xcf21d9ac, k("Mean 18 (NTSC)", Sg, 0, 0x0000, false, false)),
    (0xcf648e88, k("Winter Games (NTSC, older?)", Sg, 16, 0x0000, false, false)),
    (0xd18640f0, k("Astro Fighter (NTSC)", Li, 0, 0x0000, false, false)),
    (0xd2876ee2, k("Rampage (NTSC)", Ac, 0, 0x0000, false, false)),
    (0xd34fd674, k("Lift", Li, 0, 0x0000, false, false)),
    (0xd362712e, k("Donkey Kong (PAL, demo, XM enhanced, older)", S9, 0, 0x0000, true, false)),
    (0xd44622b3, k("Bentley Bear's Crystal Quest (NTSC)", S9, 0, 0x0450, false, false)),
    (0xd581ef7b, k("Ascend", Li, 0, 0x0000, false, false)),
    (0xd5d08d7e, k("Pac-Man (NTSC)", Li, 0, 0x0000, false, false)),
    (0xd751c7a6, k("Pole Position II (PAL)", Li, 0, 0x0000, true, false)),
    (0xdb91b181, k("Tank Command (NTSC)", Sg, 0, 0x0000, false, false)),
    (0xdfb93f40, k("Asteroids (NTSC)", Li, 0, 0x0000, false, false)),
    (0xe2dc056e, k("Pac-Man Plus (NTSC)", Li, 0, 0x0000, false, false)),
    (0xe42fc700, k("Ms. Pac-Man (NTSC)", Li, 0, 0x0000, false, false)),
    (0xe51eb3bc, k("GATO (NTSC, prototype, 19870424)", Li, 0, 0x0000, false, false)),
    (0xe5d714b0, k("F-18 Hornet (PAL)", Ab, 0, 0x0000, true, false)),
    (0xe645fd1f, k("Crack'ed (NTSC)", Sg, 0, 0x0000, false, false)),
    (0xe64a5cde, k("Food Fight (NTSC)", Li, 0, 0x0000, false, false)),
    (0xe8c2a662, k("Rampart (prototype)", Sg, 0, 0x0000, false, false)),
    (0xe920a2dc, k("Super Pac-Man (PAL)", Li, 0, 0x0000, true, false)),
    (0xea240bf3, k("Meteor Shower (PAL)", Li, 0, 0x0000, true, false)),
    (0xea42ff6e, k("Scramble (NTSC)", Li, 0, 0x0000, false, false)),
    (0xed0a587d, k("Barnyard Blaster (NTSC)", Sg, 0, 0x0000, false, true)),
    (0xef2d2560, k("Space Duel (NTSC)", Li, 0, 0x0000, false, false)),
    (0xefab7077, k("Dig Dug (PAL)", Li, 0, 0x0000, true, false)),
    (0xefad3d9d, k("Mario Bros. (PAL)", Li, 0, 0x0000, true, false)),
    (0xf20773d5, k("Double Dragon (NTSC)", Ac, 0, 0x0000, false, false)),
    (0xf26621e3, k("Klax (NTSC, prototype)", Sg, 0, 0x0000, false, false)),
    (0xf33d4dfa, k("Pete Rose Baseball (NTSC)", Li, 0, 0x0000, false, false)),
    (0xff6dd806, k("Astro Blaster (NTSC)", Li, 0, 0x0000, false, false)),
    (0xff7a4c60, k("Missing In Action (prototype)", S9, 0, 0x0000, false, false)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn table_is_sorted_and_unique() {
        for w in TABLE.windows(2) {
            assert!(w[0].0 < w[1].0, "CRC {:08x} идёт не по порядку", w[1].0);
        }
        assert!(TABLE.len() > 150);
    }

    #[test]
    fn known_carts_are_found() {
        // Winter Games — SuperGame с 16 КБ RAM на $4000
        let k = lookup_crc(0x8981b531).unwrap();
        assert_eq!((k.mapper, k.ram_kb, k.pokey, k.pal), (Sg, 16, 0, false));
        // Galaga (NTSC) — 32 КБ без банков
        let k = lookup_crc(0x1a0a3eb3).unwrap();
        assert_eq!((k.mapper, k.ram_kb, k.pokey), (Li, 0, 0));
        // Commando — SuperGame с POKEY на $4000
        let k = lookup_crc(0xcd1a98c5).unwrap();
        assert_eq!((k.mapper, k.pokey), (Sg, 0x4000));
        // Alien Brigade — 144 КБ и световой пистолет
        let k = lookup_crc(0xc8849d36).unwrap();
        assert_eq!((k.mapper, k.gun), (S9, true));
        // Tower Toppler — 8 КБ зеркальной RAM; Ballblazer PAL — POKEY и регион PAL
        assert_eq!(lookup_crc(0x4407ba04).unwrap().ram_kb, 8);
        let k = lookup_crc(0xaff85565).unwrap();
        assert_eq!((k.pokey, k.pal), (0x4000, true));
        assert_eq!(lookup_crc(0xDEAD_BEEF), None);
    }
}
