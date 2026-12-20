//! SAMPLE DATA ONLY.
//!
//! Every server and news story below is fictional placeholder content that
//! mirrors the approved prototype (`design/gta-6-rp-launcher-design/src/data`).
//! Nothing here is fetched from a backend, and no real game or server is
//! implied. It is replaced once the server catalog and news contracts exist.
//!
//! The catalog state (selected server, favourites, filters, read flags) is
//! plain in-memory UI state owned by the UI thread. The callbacks below do no
//! file, network or hashing work.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::{MainWindow, NewsItem, ServerInfo, Shot, UiState};

/// Photo indexes into `Art.pic` in state.slint.
pub mod img {
    pub const CARS: i32 = 1;
    pub const HEIST: i32 = 2;
    pub const MARINA: i32 = 3;
    pub const NEON: i32 = 4;
    pub const KEYS: i32 = 5;
    pub const SWAMP: i32 = 6;
}

/// A crop of a photo: image, focus (0..1) and zoom, plus an optional mood.
#[must_use]
pub fn shot(img: i32, fx: f32, fy: f32, zoom: f32, mood: Option<u32>) -> Shot {
    Shot {
        img,
        fx,
        fy,
        zoom,
        mood: Color::from_argb_encoded(0xff00_0000 | mood.unwrap_or(0)),
        has_mood: mood.is_some(),
    }
}

pub struct SampleServer {
    pub id: &'static str,
    pub name: &'static str,
    pub district: &'static str,
    pub long: &'static str,
    pub online: u32,
    pub max: u32,
    pub ping: u32,
    /// 0 online, 1 busy, 2 maintenance
    pub status: i32,
    pub region: &'static str,
    pub mode: &'static str,
    pub tags: &'static [&'static str],
    pub features: &'static [&'static str],
    /// (image, focus x, focus y, zoom, mood)
    pub photo: (i32, f32, f32, f32, u32),
    pub whitelist: bool,
    pub queue: u32,
    /// Minutes per queue place.
    pub queue_pace: f64,
    /// Uptime in percent over 30 days (the label carries the unit).
    pub uptime: &'static str,
    pub back: &'static str,
    pub entry: &'static str,
    pub age: i32,
}

pub const SERVERS: [SampleServer; 6] = [
    SampleServer {
        id: "sunset",
        name: "Sunset",
        district: "Ocean Drive",
        long: "Флагман DreamRP. Живая экономика, госструктуры, семьи и картели — здесь начинаются самые громкие истории города.",
        online: 1284,
        max: 2000,
        ping: 24,
        status: 0,
        region: "Франкфурт",
        mode: "Classic RP",
        tags: &["RU", "Голос"],
        features: &[
            "Голосовой чат 3D",
            "48 работ и бизнесов",
            "Сезонные ивенты",
            "Помощь новичкам в игре",
        ],
        photo: (img::NEON, 0.26, 0.52, 1.12, 0x00ff_5c8a),
        whitelist: false,
        queue: 0,
        queue_pace: 0.3,
        uptime: "99,98",
        back: "",
        entry: "",
        age: 0,
    },
    SampleServer {
        id: "midnight",
        name: "Midnight",
        district: "Little Havana",
        long: "Молодой сервер с незанятым рынком недвижимости и свободными местами в организациях. Лучший выбор, чтобы начать с нуля.",
        online: 968,
        max: 2000,
        ping: 27,
        status: 0,
        region: "Франкфурт",
        mode: "Classic RP",
        tags: &["RU", "Голос"],
        features: &[
            "Свободная недвижимость",
            "Опыт ×2 до 10 уровня",
            "Голосовой чат 3D",
            "Общие ивенты с Sunset",
        ],
        photo: (img::HEIST, 0.86, 0.46, 1.3, 0x006d_7cff),
        whitelist: false,
        queue: 0,
        queue_pace: 0.3,
        uptime: "99,95",
        back: "",
        entry: "",
        age: 0,
    },
    SampleServer {
        id: "harbor",
        name: "Harbor",
        district: "Порт и марина",
        long: "Сервер для тех, кто любит торговлю: порт, грузоперевозки, яхтенные причалы и серый рынок. В часы пик бывает очередь.",
        online: 1876,
        max: 2000,
        ping: 31,
        status: 1,
        region: "Варшава",
        mode: "Economy RP",
        tags: &["RU", "Голос"],
        features: &[
            "Расширенная экономика",
            "Морская логистика",
            "Аукцион недвижимости",
            "Приоритетный вход для Prime",
        ],
        photo: (img::MARINA, 0.60, 0.30, 1.1, 0x00ff_b547),
        whitelist: false,
        queue: 14,
        queue_pace: 0.3,
        uptime: "99,91",
        back: "",
        entry: "",
        age: 0,
    },
    SampleServer {
        id: "coral",
        name: "Coral Keys",
        district: "Острова",
        long: "Для тех, кто ценит глубину. Обязательные отыгровки, реалистичные ранения и последствия каждого решения.",
        online: 412,
        max: 800,
        ping: 33,
        status: 0,
        region: "Франкфурт",
        mode: "Hardcore RP",
        tags: &["RU", "18+"],
        features: &[
            "Перманентная смерть",
            "Реалистичная медицина",
            "Минимальный HUD",
            "Строгие отыгровки",
        ],
        photo: (img::KEYS, 0.46, 0.70, 1.15, 0x002f_d3c9),
        whitelist: false,
        queue: 0,
        queue_pace: 0.3,
        uptime: "99,97",
        back: "",
        entry: "Перед первым входом — тест по правилам, 10 вопросов",
        age: 18,
    },
    SampleServer {
        id: "mangrove",
        name: "Mangrove",
        district: "Болота",
        long: "Полигон DreamRP: здесь раньше всех появляются новые системы — охота, аэролодки, экспедиции. Прогресс может сбрасываться.",
        online: 126,
        max: 300,
        ping: 44,
        status: 0,
        region: "Хельсинки",
        mode: "Бета-тест",
        tags: &["Бета"],
        features: &[
            "Ранний доступ к механикам",
            "Связь с разработчиками",
            "Награды за баг-репорты",
            "Возможны вайпы",
        ],
        photo: (img::SWAMP, 0.62, 0.58, 1.25, 0x008f_d45e),
        whitelist: true,
        queue: 0,
        queue_pace: 0.3,
        uptime: "98,40",
        back: "",
        entry: "",
        age: 0,
    },
    SampleServer {
        id: "ember",
        name: "Ember",
        district: "Промзона",
        long: "Переезжаем на новое железо с повышенным тикрейтом. Персонажи и имущество в безопасности.",
        online: 0,
        max: 1500,
        ping: 0,
        status: 2,
        region: "Варшава",
        mode: "Classic RP",
        tags: &["RU"],
        features: &[
            "Тикрейт 60 Гц после работ",
            "Компенсация: 3 дня Prime",
            "Все данные сохранены",
        ],
        photo: (img::CARS, 0.40, 0.08, 1.55, 0x00ff_4d3d),
        whitelist: false,
        queue: 0,
        queue_pace: 0.3,
        uptime: "—",
        back: "18:00",
        entry: "",
        age: 0,
    },
];

/// The player's sample characters: (server id, name, level, last seen).
pub const CHARACTERS_ON: [(&str, &str, i32, &str); 2] = [
    ("sunset", "Vince Moreno", 27, "вчера"),
    ("coral", "Dario Kane", 11, "3 дня назад"),
];

struct SampleNews {
    id: &'static str,
    category: &'static str,
    title: &'static str,
    excerpt: &'static str,
    date: &'static str,
    read_time: &'static str,
    photo: (i32, f32, f32, f32),
    author: &'static str,
    body: &'static [&'static str],
    highlights: &'static [&'static str],
    read: bool,
}

const NEWS: [SampleNews; 6] = [
    SampleNews {
        id: "neon-tide",
        category: "Событие",
        title: "Сезон 2 «Неоновый прилив»: ночные гонки возвращаются",
        excerpt: "Лобби со ставками, шесть новых трасс и ливреи для победителей. Первый заезд — сегодня в 21:00.",
        date: "Сегодня, 14:20",
        read_time: "4 мин",
        photo: (img::CARS, 0.50, 0.74, 1.0),
        author: "Команда DreamRP",
        body: &[
            "Второй сезон открывает то, о чём вы просили с первого дня, — полноценные уличные гонки. Организаторы собирают лобби прямо в городе: под эстакадой, на парковке у марины и на набережной Ocean Drive.",
            "Каждый заезд — это ставки, зрители и риск. Полиция получает ориентировку через две минуты после старта, так что уходить от погони придётся по-настоящему. Победитель забирает банк, лучшие гонщики недели попадают в городской рейтинг.",
            "В сезонном магазине — 14 ливрей, подсветка днища и три комплекта обвесов. Всё это только косметика: скорость и управляемость по-прежнему зависят от тюнинга в мастерских игроков.",
            "Открывающий заезд Ocean Drive Sprint пройдёт сегодня в 21:00 на сервере Sunset. 64 места, призовой фонд $250 000 игровой валюты.",
        ],
        highlights: &[
            "6 новых трасс",
            "Лобби со ставками",
            "14 сезонных ливрей",
            "Рейтинг гонщиков",
        ],
        read: false,
    },
    SampleNews {
        id: "flamingo",
        category: "Обновление",
        title: "Клуб Flamingo Noir открывает двери для организаций",
        excerpt: "Первый ночной клуб под управлением игроков: персонал, касса, VIP-ложи и своя охрана.",
        date: "12 ноября",
        read_time: "3 мин",
        photo: (img::NEON, 0.74, 0.66, 1.9),
        author: "Геймдизайн",
        body: &[
            "Flamingo Noir — первое заведение, которым полностью управляют игроки. Владелец нанимает барменов, диджеев и охрану, назначает цены и решает, кого пускать за бархатный канат.",
            "Клуб приносит доход, только когда в нём есть гости. Никакой пассивной прибыли — только атмосфера, мероприятия и репутация.",
            "Аукцион на право управления стартует в пятницу. Участвовать могут организации от 12 человек.",
        ],
        highlights: &["Управление персоналом", "VIP-ложи", "Аукцион в пятницу"],
        read: false,
    },
    SampleNews {
        id: "police",
        category: "Геймплей",
        title: "Полицейская реформа: новые погони и система розыска",
        excerpt: "Пять уровней розыска, тактические заграждения и переработанное задержание.",
        date: "9 ноября",
        read_time: "5 мин",
        photo: (img::HEIST, 0.18, 0.66, 1.45),
        author: "Геймдизайн",
        body: &[
            "Мы пересобрали взаимодействие полиции и нарушителей. Розыск теперь делится на пять уровней, и каждый открывает департаменту новые инструменты — от шипов до воздушной поддержки.",
            "Погони стали честнее для обеих сторон: появились чёткие условия для тарана, а у беглецов — окно для переговоров и сдачи.",
            "Сотрудники полиции получили новый планшет: ориентировки, штрафы и ордера теперь в одном интерфейсе.",
        ],
        highlights: &[],
        read: true,
    },
    SampleNews {
        id: "marina",
        category: "Экономика",
        title: "Недвижимость на марине: пентхаусы и причалы для яхт",
        excerpt: "42 новых объекта у воды, ипотека через банк штата и аренда причалов.",
        date: "5 ноября",
        read_time: "3 мин",
        photo: (img::MARINA, 0.22, 0.84, 1.7),
        author: "Экономика",
        body: &[
            "Район марины открыт для покупки. В продаже 42 объекта — от студий с видом на причал до двухуровневых пентхаусов.",
            "Впервые доступна ипотека: первый взнос от 20%, ставка зависит от кредитной истории персонажа.",
            "Причалы сдаются отдельно. Яхты можно использовать как жильё и как площадку для мероприятий.",
        ],
        highlights: &[],
        read: true,
    },
    SampleNews {
        id: "coral-open",
        category: "Серверы",
        title: "Coral Keys: открыт hardcore-сервер",
        excerpt: "Перманентная смерть, строгие отыгровки и тест по правилам перед входом.",
        date: "1 ноября",
        read_time: "2 мин",
        photo: (img::KEYS, 0.56, 0.18, 1.6),
        author: "Администрация",
        body: &[
            "Coral Keys — сервер для тех, кому важна глубина отыгрыша. Здесь нет меток на карте, а каждое ранение требует лечения.",
            "Перед первым входом нужно пройти тест из десяти вопросов. Три попытки в сутки.",
        ],
        highlights: &[],
        read: true,
    },
    SampleNews {
        id: "mangrove-exp",
        category: "Геймплей",
        title: "Экспедиции в Mangrove: охота, аэролодки и контрабанда",
        excerpt: "Новая зона для закрытого теста. Заявки принимаем до конца недели.",
        date: "28 октября",
        read_time: "4 мин",
        photo: (img::SWAMP, 0.30, 0.86, 1.8),
        author: "Команда DreamRP",
        body: &[
            "Болота Mangrove — самая дикая часть карты. Здесь мы тестируем охоту по лицензиям, аренду аэролодок и скрытые маршруты контрабандистов.",
            "Доступ на тестовый сервер — по заявке. Активные тестировщики получат значок в профиле.",
        ],
        highlights: &[],
        read: true,
    },
];

/// Server list filter (`Все / Избранные / Мои персонажи / Открытые`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ServerFilter {
    All,
    Favorites,
    Characters,
    Open,
}

impl ServerFilter {
    fn parse(key: &str) -> Self {
        match key {
            "fav" => Self::Favorites,
            "chars" => Self::Characters,
            "open" => Self::Open,
            _ => Self::All,
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Favorites => "fav",
            Self::Characters => "chars",
            Self::Open => "open",
        }
    }
}

/// Mutable part of a sample server.
#[derive(Clone, Copy, Debug)]
struct Live {
    online: u32,
    ping: u32,
    favorite: bool,
}

struct CatalogState {
    live: Vec<Live>,
    selected: usize,
    filter: ServerFilter,
    query: String,
    read: Vec<bool>,
    news_filter: String,
    pending: Vec<bool>,
    seed: u32,
}

/// The player's character on `server_id`, if any.
#[must_use]
pub fn character_on(server_id: &str) -> Option<(&'static str, i32, &'static str)> {
    CHARACTERS_ON
        .iter()
        .find(|(id, ..)| *id == server_id)
        .map(|(_, name, level, last)| (*name, *level, *last))
}

impl CatalogState {
    fn new() -> Self {
        Self {
            live: SERVERS
                .iter()
                .map(|server| Live {
                    online: server.online,
                    ping: server.ping,
                    favorite: matches!(server.id, "sunset" | "coral"),
                })
                .collect(),
            selected: 0,
            filter: ServerFilter::All,
            query: String::new(),
            read: NEWS.iter().map(|news| news.read).collect(),
            news_filter: "all".to_owned(),
            pending: vec![false; SERVERS.len()],
            seed: 0x2545_f491,
        }
    }

    /// Small deterministic generator for the sample player-count wobble.
    fn next_unit(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        #[allow(clippy::cast_precision_loss)] // Only the top 16 bits are used.
        let unit = (self.seed >> 16) as f32 / 65_536.0;
        unit
    }

    /// One step of the sample "live" numbers (every few seconds).
    fn wobble(&mut self) {
        for index in 0..self.live.len() {
            let server = &SERVERS[index];
            if server.status == 2 {
                continue;
            }
            let delta_online = ((self.next_unit() - 0.46) * 7.0).round();
            let delta_ping = ((self.next_unit() - 0.5) * 3.0).round();
            let live = &mut self.live[index];
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            #[allow(clippy::cast_sign_loss)] // Clamped to a positive range below.
            {
                live.online = (live.online as f32 + delta_online)
                    .clamp(40.0, (server.max - 20) as f32) as u32;
                live.ping = (live.ping as f32 + delta_ping).clamp(18.0, 58.0) as u32;
            }
        }
    }

    fn server_matches(&self, index: usize) -> bool {
        let server = &SERVERS[index];
        match self.filter {
            ServerFilter::Favorites if !self.live[index].favorite => return false,
            ServerFilter::Characters if character_on(server.id).is_none() => return false,
            ServerFilter::Open if server.status == 2 || server.whitelist => return false,
            _ => {}
        }
        let needle = self.query.trim().to_lowercase();
        needle.is_empty()
            || format!("{} {} {}", server.name, server.district, server.mode)
                .to_lowercase()
                .contains(&needle)
    }

    fn visible_servers(&self) -> Vec<usize> {
        (0..SERVERS.len())
            .filter(|index| self.server_matches(*index))
            .collect()
    }

    fn visible_news(&self) -> Vec<usize> {
        (0..NEWS.len())
            .filter(|index| self.news_filter == "all" || NEWS[*index].category == self.news_filter)
            .collect()
    }

    fn players_online(&self) -> u32 {
        self.live.iter().map(|live| live.online).sum()
    }

    fn servers_open() -> usize {
        SERVERS.iter().filter(|server| server.status != 2).count()
    }

    fn unread(&self) -> usize {
        self.read.iter().filter(|read| !**read).count()
    }
}

fn to_model<T: Clone + 'static, I: IntoIterator<Item = T>>(items: I) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items.into_iter().collect::<Vec<T>>()))
}

fn strings(items: &[&str]) -> ModelRc<SharedString> {
    to_model(items.iter().map(|item| SharedString::from(*item)))
}

pub fn count_i32(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

fn count_u32(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// The photo crop of a sample server.
#[must_use]
pub fn server_shot(server: &SampleServer) -> Shot {
    let (image, fx, fy, zoom, mood) = server.photo;
    shot(image, fx, fy, zoom, Some(mood))
}

fn server_info(index: usize, state: &CatalogState) -> ServerInfo {
    let server = &SERVERS[index];
    let live = state.live[index];
    let character = character_on(server.id);
    ServerInfo {
        idx: count_i32(index),
        id: server.id.into(),
        name: server.name.into(),
        district: server.district.into(),
        long_text: server.long.into(),
        online: count_u32(live.online),
        max: count_u32(server.max),
        ping: count_u32(live.ping),
        status: server.status,
        region: server.region.into(),
        mode: server.mode.into(),
        tags: strings(server.tags),
        features: strings(server.features),
        shot: server_shot(server),
        whitelist: server.whitelist,
        pending: state.pending[index],
        queue: count_u32(server.queue),
        uptime: server.uptime.into(),
        back: server.back.into(),
        entry: server.entry.into(),
        age: server.age,
        favorite: live.favorite,
        char_name: character.map_or("", |c| c.0).into(),
        char_level: character.map_or(0, |c| c.1),
        char_last: character.map_or("", |c| c.2).into(),
    }
}

fn news_info(index: usize, state: &CatalogState) -> NewsItem {
    let news = &NEWS[index];
    let (image, fx, fy, zoom) = news.photo;
    NewsItem {
        idx: count_i32(index),
        id: news.id.into(),
        category: news.category.into(),
        title: news.title.into(),
        excerpt: news.excerpt.into(),
        date: news.date.into(),
        read_time: news.read_time.into(),
        shot: shot(image, fx, fy, zoom, None),
        author: news.author.into(),
        body: strings(news.body),
        highlights: strings(news.highlights),
        read: state.read[index],
    }
}

/// Everything the Rust side keeps alive for the UI thread.
struct Catalog {
    state: RefCell<CatalogState>,
    servers: Rc<VecModel<ServerInfo>>,
    visible_servers: Rc<VecModel<ServerInfo>>,
    news: Rc<VecModel<NewsItem>>,
    visible_news: Rc<VecModel<NewsItem>>,
    home_news: Rc<VecModel<NewsItem>>,
}

impl Catalog {
    fn push_summary(&self, ui: &UiState<'_>) {
        let state = self.state.borrow();
        ui.set_players_online(count_u32(state.players_online()));
        ui.set_servers_open(count_i32(CatalogState::servers_open()));
        ui.set_servers_total(count_i32(SERVERS.len()));
        ui.set_selected_server(count_i32(state.selected));
        ui.set_server_filter(state.filter.key().into());
        ui.set_server_query(state.query.clone().into());
    }

    /// Replace the filtered server list (filter, query or favourites changed).
    fn rebuild_servers(&self, ui: &UiState<'_>) {
        let state = self.state.borrow();
        self.servers.set_vec(
            (0..SERVERS.len())
                .map(|i| server_info(i, &state))
                .collect::<Vec<_>>(),
        );
        self.visible_servers.set_vec(
            state
                .visible_servers()
                .into_iter()
                .map(|i| server_info(i, &state))
                .collect::<Vec<_>>(),
        );
        drop(state);
        self.push_summary(ui);
    }

    /// Update numbers in place so hover and scroll positions survive.
    fn refresh_live(&self, ui: &UiState<'_>) {
        let state = self.state.borrow();
        for index in 0..self.servers.row_count() {
            self.servers.set_row_data(index, server_info(index, &state));
        }
        for row in 0..self.visible_servers.row_count() {
            if let Some(item) = self.visible_servers.row_data(row) {
                let index = usize::try_from(item.idx).unwrap_or(0);
                self.visible_servers
                    .set_row_data(row, server_info(index, &state));
            }
        }
        drop(state);
        self.push_summary(ui);
    }

    fn rebuild_news(&self, ui: &UiState<'_>) {
        let state = self.state.borrow();
        self.news.set_vec(
            (0..NEWS.len())
                .map(|i| news_info(i, &state))
                .collect::<Vec<_>>(),
        );
        self.visible_news.set_vec(
            state
                .visible_news()
                .into_iter()
                .map(|i| news_info(i, &state))
                .collect::<Vec<_>>(),
        );
        self.home_news
            .set_vec((1..4).map(|i| news_info(i, &state)).collect::<Vec<_>>());
        ui.set_news_filter(state.news_filter.clone().into());
        ui.set_unread_news(count_i32(state.unread()));
    }
}

fn notify(ui: &UiState<'_>, tone: &str, title: &str, text: &str) {
    ui.invoke_notify(tone.into(), title.into(), text.into(), "".into(), "".into());
}

/// Fill the sample catalog into the UI and wire its callbacks.
///
/// Returns the timer that animates the sample player counts; the caller keeps
/// it alive for the lifetime of the window.
#[allow(clippy::too_many_lines)] // One place wires the sample catalog.
pub fn bind(window: &MainWindow) -> Timer {
    let ui = window.global::<UiState>();
    let catalog = Rc::new(Catalog {
        state: RefCell::new(CatalogState::new()),
        servers: Rc::new(VecModel::default()),
        visible_servers: Rc::new(VecModel::default()),
        news: Rc::new(VecModel::default()),
        visible_news: Rc::new(VecModel::default()),
        home_news: Rc::new(VecModel::default()),
    });

    ui.set_servers(ModelRc::from(catalog.servers.clone()));
    ui.set_servers_visible(ModelRc::from(catalog.visible_servers.clone()));
    ui.set_news(ModelRc::from(catalog.news.clone()));
    ui.set_news_visible(ModelRc::from(catalog.visible_news.clone()));
    ui.set_news_home(ModelRc::from(catalog.home_news.clone()));
    catalog.rebuild_servers(&ui);
    catalog.rebuild_news(&ui);

    let weak = window.as_weak();
    let shared = Rc::clone(&catalog);
    ui.on_select_server(move |index, silent| {
        let Some(window) = weak.upgrade() else { return };
        let ui = window.global::<UiState>();
        let Some(index) = usize::try_from(index).ok().filter(|i| *i < SERVERS.len()) else {
            return;
        };
        if ui.get_server_locked() {
            return;
        }
        {
            let mut state = shared.state.borrow_mut();
            if state.selected == index {
                return;
            }
            state.selected = index;
        }
        shared.push_summary(&ui);
        ui.invoke_play_action("refresh".into());
        if !silent {
            let server = &SERVERS[index];
            notify(
                &ui,
                "success",
                &format!("Выбран сервер {}", server.name),
                &format!("{} · {}", server.mode, server.district),
            );
        }
    });

    let weak = window.as_weak();
    let shared = Rc::clone(&catalog);
    ui.on_toggle_favorite(move |index| {
        let Some(window) = weak.upgrade() else { return };
        let Some(index) = usize::try_from(index).ok().filter(|i| *i < SERVERS.len()) else {
            return;
        };
        {
            let mut state = shared.state.borrow_mut();
            state.live[index].favorite = !state.live[index].favorite;
        }
        shared.rebuild_servers(&window.global::<UiState>());
    });

    let weak = window.as_weak();
    let shared = Rc::clone(&catalog);
    ui.on_set_server_filter(move |key| {
        let Some(window) = weak.upgrade() else { return };
        shared.state.borrow_mut().filter = ServerFilter::parse(key.as_str());
        shared.rebuild_servers(&window.global::<UiState>());
    });

    let weak = window.as_weak();
    let shared = Rc::clone(&catalog);
    ui.on_set_server_query(move |query| {
        let Some(window) = weak.upgrade() else { return };
        shared.state.borrow_mut().query = query.to_string();
        shared.rebuild_servers(&window.global::<UiState>());
    });

    let weak = window.as_weak();
    let shared = Rc::clone(&catalog);
    ui.on_set_news_filter(move |category| {
        let Some(window) = weak.upgrade() else { return };
        shared.state.borrow_mut().news_filter = category.to_string();
        shared.rebuild_news(&window.global::<UiState>());
    });

    let weak = window.as_weak();
    let shared = Rc::clone(&catalog);
    ui.on_mark_read(move |index| {
        let Some(window) = weak.upgrade() else { return };
        let Some(index) = usize::try_from(index).ok().filter(|i| *i < NEWS.len()) else {
            return;
        };
        {
            let mut state = shared.state.borrow_mut();
            if state.read[index] {
                return;
            }
            state.read[index] = true;
        }
        shared.rebuild_news(&window.global::<UiState>());
    });

    let weak = window.as_weak();
    let shared = Rc::clone(&catalog);
    ui.on_read_all_notes(move || {
        let Some(window) = weak.upgrade() else { return };
        let ui = window.global::<UiState>();
        ui.set_notes_read(true);
        shared
            .state
            .borrow_mut()
            .read
            .iter_mut()
            .for_each(|r| *r = true);
        shared.rebuild_news(&ui);
    });

    // Sample "live" player counts, as in the design (every 3.2 s). Frozen
    // while snapshots are taken, like the prototype's `?still`.
    let timer = Timer::default();
    if cfg!(feature = "dev-snapshots") && std::env::var("GTA6RP_SNAPSHOT_DIR").is_ok() {
        return timer;
    }
    let weak = window.as_weak();
    let shared = Rc::clone(&catalog);
    timer.start(
        TimerMode::Repeated,
        Duration::from_millis(3200),
        move || {
            let Some(window) = weak.upgrade() else { return };
            let ui = window.global::<UiState>();
            if ui.get_loading() || ui.get_offline() {
                return;
            }
            shared.state.borrow_mut().wobble();
            shared.refresh_live(&ui);
        },
    );
    timer
}

/// Index of a sample server by id (snapshots).
#[cfg(feature = "dev-snapshots")]
pub fn sample_server_index(id: &str) -> i32 {
    SERVERS
        .iter()
        .position(|server| server.id == id)
        .map_or(0, count_i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_servers_fit_their_capacity() {
        for server in &SERVERS {
            assert!(server.online <= server.max, "{}", server.name);
        }
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = SERVERS.iter().map(|server| server.id).collect();
        ids.extend(NEWS.iter().map(|news| news.id));
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), before);
    }

    #[test]
    fn filters_servers() {
        let mut state = CatalogState::new();
        assert_eq!(state.visible_servers().len(), SERVERS.len());
        state.filter = ServerFilter::Favorites;
        assert_eq!(state.visible_servers(), vec![0, 3]);
        state.filter = ServerFilter::Characters;
        assert_eq!(state.visible_servers(), vec![0, 3]);
        state.filter = ServerFilter::Open;
        // Neither the whitelist server nor the one in maintenance.
        assert_eq!(state.visible_servers(), vec![0, 1, 2, 3]);
        state.filter = ServerFilter::All;
        state.query = "  ocean ".to_owned();
        assert_eq!(state.visible_servers(), vec![0]);
        state.query = "HAVANA".to_owned();
        assert_eq!(state.visible_servers(), vec![1]);
        state.query = "zzz".to_owned();
        assert_eq!(state.visible_servers(), Vec::<usize>::new());
    }

    #[test]
    fn filters_news_and_counts_unread() {
        let mut state = CatalogState::new();
        assert_eq!(state.unread(), 2);
        assert_eq!(state.visible_news().len(), NEWS.len());
        state.news_filter = "Геймплей".to_owned();
        assert_eq!(state.visible_news(), vec![2, 5]);
        state.news_filter = "Нет такой".to_owned();
        assert_eq!(state.visible_news(), Vec::<usize>::new());
    }

    #[test]
    fn wobble_keeps_counts_in_range() {
        let mut state = CatalogState::new();
        for _ in 0..2000 {
            state.wobble();
        }
        for (server, live) in SERVERS.iter().zip(&state.live) {
            if server.status == 2 {
                assert_eq!(live.online, 0);
                assert_eq!(live.ping, 0);
            } else {
                assert!(
                    (40..=server.max - 20).contains(&live.online),
                    "{}",
                    server.name
                );
                assert!((18..=58).contains(&live.ping), "{}", server.name);
            }
        }
    }

    #[test]
    fn counts_players_and_open_servers() {
        let state = CatalogState::new();
        assert_eq!(state.players_online(), 4666);
        assert_eq!(CatalogState::servers_open(), 5);
    }

    #[test]
    fn characters_live_on_their_servers() {
        assert_eq!(character_on("sunset").map(|c| c.0), Some("Vince Moreno"));
        assert!(character_on("ember").is_none());
    }
}
