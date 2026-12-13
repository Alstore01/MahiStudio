//! Original studio SVGs plus the service marks listed in assets/icons/providers.
//! Rasterize once at 3x for both CPU and GPU backends.
use super::*;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

macro_rules! studio_icons {
    ($($name:ident => $file:literal,)+ ; $($provider:ident => $asset:literal,)+) => {
        #[derive(Clone,Copy,Debug,Eq,PartialEq,Hash)]
        pub enum Mark { $($name,)+ $($provider,)+ MahiRouter }
        impl Mark {
            fn source(self)->&'static str{
                match self {
                    Self::MahiRouter=>unreachable!("MahiRouter supplies a JPEG"),
                    $(Self::$provider=>include_str!(concat!("../../../../assets/icons/providers/",$asset,".svg")),)+
                    $(Self::$name=>include_str!(concat!("../../../../assets/icons/studio/",$file,".svg")),)+
                }
            }
            #[cfg(test)]
            const ALL:&[Self]=&[$(Self::$name,)+];
            const PROVIDERS:&[Self]=&[$(Self::$provider,)+];
        }
    }
}
studio_icons! {
    Fork => "fork",
    Meter => "meter",
    Account => "account",
    Relay => "relay",
    Minimize => "minimize",
    Maximize => "maximize",
    Close => "close",
    Down => "down",
    Up => "up",
    Arrow => "arrow",
    Swap => "swap",
    Plus => "plus",
    Tick => "tick",
    Stop => "stop",
    Panel => "panel",
    Pin => "pin",
    Unpin => "unpin",
    Search => "search",
    Edit => "edit",
    Copy => "copy",
    Clock => "clock",
    Alert => "alert",
    Refresh => "refresh",
    Send => "send",
    Home => "home",
    Compose => "compose",
    Folder => "folder",
    Project => "project",
    Cog => "cog",
    Agent => "agent",
    Pair => "pair",
    Skill => "skill",
    Note => "note",
    Archive => "archive",
    Chat => "chat",
    Code => "code",
    Branch => "branch",
    Queue => "queue",
    Bolt => "bolt",
    Cloud => "cloud",
    Language => "language",
    Palette => "palette",
    Route => "route",
    Permission => "permission",
    Plan => "plan",
    Patch => "patch",
    Adaptive => "adaptive",
    Request => "request",
    Auto => "auto",
    Turbo => "turbo",
    Compass => "compass",
    Inspect => "inspect",
    Bug => "bug",
    Privacy => "privacy",
    Clean => "clean",
    Test => "test",
    Structure => "structure",
    Memory => "memory",
    Refactor => "refactor",
    Docs => "docs",
    Access => "access",
    Minutes => "minutes",
    Release => "release",
    Rust => "rust",
    Data => "data",
    Summary => "summary",
    Coder => "coder",
    Reviewer => "reviewer",
    Arbiter => "arbiter",
    Plug => "plug",
    Provider => "provider",
    Download => "download",
    Notebook => "notebook",
    Connect => "connect",
    Detach => "detach",
    Picture => "picture",
    Video => "video",
    Markdown => "markdown",
    Extension => "extension",
    Draft => "draft",
    Success => "success",
    Restore => "restore",
    Confirm => "confirm",
    Local => "local",
    Router => "router",
    Prism => "prism",
    Orbit => "orbit",
    Shell => "shell",
    Knot => "knot",
    Lens => "lens",
    Flame => "flame",
    Axis => "axis",
    Feather => "feather",
    Wave => "wave",
    Crown => "crown",
    Helix => "helix",
    Comet => "comet",
    ;
    CodeBuddy => "codebuddy-color",
    Copilot => "github-copilot-cli",
    Qoder => "qoder",
    Cursor => "cursor",
    Augment => "auggie",
    Antigravity => "antigravity",
    Codex => "codex-color",
    OpenRouter => "openrouter",
    OpenAI => "codex",
    Gemini => "gemini-color",
    Claude => "claude",
    DeepSeek => "deepseek-color",
    Qwen => "qwen",
    Ollama => "ollama",
    Meta => "meta-color",
    Mistral => "mistral-color",
    Xai => "xai",
    Nvidia => "nvidia-color",
    Kimi => "kimi-color",
    Zai => "zai",
    Groq => "groq",
    Cerebras => "cerebras-color",
    Together => "together-color",
    Fireworks => "fireworks-color",
    DeepInfra => "deepinfra-color",
    SiliconFlow => "siliconcloud-color",
    SambaNova => "sambanova-color",
    Novita => "novita-color",
    Huggingface => "huggingface-color",
    Vercel => "vercel",
    Venice => "venice-color",
    Minimax => "minimax-color",
    Opencode => "opencode",
    Cohere => "cohere-color",
    Nebius => "nebius",
    Chutes => "chutes",
    Featherless => "featherless-color",
    Poe => "poe-color",
    Friendli => "friendli",
    Zhipu => "zhipu-color",
    Inception => "inception",
    Inference => "inference",
    Stepfun => "stepfun-color",
    Xiaomimimo => "xiaomimimo",
    Modelscope => "modelscope-color",
    Digitalocean => "digitalocean",
    Baseten => "baseten",
    Arcee => "arcee-color",
    Longcat => "longcat-color",
    Aimlapi => "aimlapi",
    Llmgateway => "llmgateway",
    Zenmux => "zenmux",
    Ionet => "ionet",
    Gmicloud => "gmicloud",
    Phala => "phala-color",
    Crusoe => "crusoe-color",
    Greenpt => "greenpt-color",
    Qiniu => "qiniu-color",
    Volcengine => "volcengine-color",
    Wandb => "wandb-color",
    Tencentcloud => "tencentcloud-color",

}
const MAHI_ROUTER: &[u8] = include_bytes!("../../../../assets/icons/providers/mahirouter.jpg");
type Ink = [u8; 4];
type Cache = HashMap<(Mark, Ink), picture::Handle>;
thread_local! {
    static MODELS:RefCell<HashMap<String, Mark>>=RefCell::new(HashMap::new());
    static CACHE:RefCell<Cache>=RefCell::new(HashMap::new());
    static ACCENT:Cell<Ink>=const {Cell::new([141,154,255,255])};
}
pub fn set_accent(color: Color) {
    let mut rgba = color.into_rgba8();
    for value in &mut rgba[..3] {
        *value = (*value as u16 * 2 / 3 + 85) as u8;
    }
    if ACCENT.replace(rgba) != rgba {
        CACHE.with_borrow_mut(|c| c.clear());
    }
}
pub fn icon(mark: Mark, size: u32, tint: Color) -> iced::widget::Image<picture::Handle> {
    let ink = if mark == Mark::MahiRouter || Mark::PROVIDERS.contains(&mark) {
        WHITE
    } else {
        tint
    }
    .into_rgba8();
    let h = CACHE.with_borrow_mut(|cache| {
        cache
            .entry((mark, ink))
            .or_insert_with(|| draw(mark, ink))
            .clone()
    });
    image(h).width(size).height(size)
}
fn raster(mark: Mark, ink: Ink) -> tiny_skia::Pixmap {
    let accent =
        if ink == GOLD.into_rgba8() || ink == AQUA.into_rgba8() || ink == CORAL.into_rgba8() {
            ink
        } else {
            ACCENT.get()
        };
    let color = |rgba: Ink| format!("#{:02x}{:02x}{:02x}", rgba[0], rgba[1], rgba[2]);
    let source = mark
        .source()
        .replace(
            "currentColor",
            match mark {
                Mark::Claude => "#D97757",
                Mark::Qwen => "#9B8BFF",
                Mark::CodeBuddy => "#69adff",
                Mark::Augment => "#64dbbc",
                _ => "#F6F7FB",
            },
        )
        .replace("#dce3f6", &color(ink))
        .replace("#8d9aff", &color(accent));
    let tree = resvg::usvg::Tree::from_str(&source, &Default::default())
        .expect("invalid built-in studio SVG");
    let mut pix = tiny_skia::Pixmap::new(72, 72).unwrap();
    let size = tree.size();
    let scale = 72.0 / size.width().max(size.height());
    let centered = tiny_skia::Transform::from_row(
        scale,
        0.,
        0.,
        scale,
        (72. - scale * size.width()) / 2.,
        (72. - scale * size.height()) / 2.,
    );
    resvg::render(&tree, centered, &mut pix.as_mut());
    pix
}
fn draw(mark: Mark, ink: Ink) -> picture::Handle {
    if mark == Mark::MahiRouter {
        return picture::Handle::from_bytes(MAHI_ROUTER);
    }
    let map = raster(mark, ink);
    let bytes = map
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let pixel = pixel.demultiply();
            [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
        })
        .collect::<Vec<_>>();
    picture::Handle::from_rgba(72, 72, bytes)
}
const EMBLEMS: [Mark; 12] = {
    use Mark::*;
    [
        Prism, Orbit, Shell, Knot, Lens, Flame, Axis, Feather, Wave, Crown, Helix, Comet,
    ]
};
fn index(name: &str) -> usize {
    let hash = name
        .bytes()
        .fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    ((hash ^ (hash >> 16)) as usize) % EMBLEMS.len()
}
// Resolve collisions within each block of distinct IDs in saved catalog order.
// The same ID has the same mark in menus, history and settings.
pub fn set_models<'a>(names: impl IntoIterator<Item = &'a str>) {
    let mut used = [false; EMBLEMS.len()];
    let mut badges = HashMap::new();
    for name in names {
        if badges.contains_key(name) || brand(name).is_some() {
            continue;
        }
        if badges.len() % EMBLEMS.len() == 0 {
            used.fill(false);
        }
        let mut i = index(name);
        while used[i] {
            i = (i + 1) % EMBLEMS.len();
        }
        used[i] = true;
        badges.insert(name.to_owned(), EMBLEMS[i]);
    }
    MODELS.set(badges);
}
pub fn agent(kind: Agent) -> Mark {
    match kind {
        Agent::Antigravity => Mark::Antigravity,
        Agent::CodeBuddy | Agent::CodeBuddyCn => Mark::CodeBuddy,
        Agent::Copilot => Mark::Copilot,
        Agent::Cursor => Mark::Cursor,
        Agent::Qoder => Mark::Qoder,
        Agent::Augment => Mark::Augment,
        Agent::Gemini => Mark::Gemini,
    }
}
pub fn service(service: Service) -> Mark {
    match service {
        Service::ChatGpt => Mark::Codex,
        Service::OpenRouter => Mark::OpenRouter,
    }
}
pub fn brand(id: &str) -> Option<Mark> {
    use Mark::*;
    if let Some(provider) = crate::Agent::ALL
        .into_iter()
        .find(|a| id.eq_ignore_ascii_case(a.label()))
    {
        return Some(agent(provider));
    }
    let id = id.trim().to_ascii_lowercase();
    let slug = id.rsplit('/').next().unwrap_or(&id);
    if slug.contains("codex") {
        return Some(Codex);
    }
    for (keys, logo) in [
        (
            &["openai", "gpt-", "chatgpt", "o1-", "o3-", "o4-"][..],
            OpenAI,
        ),
        (&["gemini", "gemma", "google gemini"], Gemini),
        (&["hugging face"], Huggingface),
        (&["vercel ai gateway"], Vercel),
        (&["venice"], Venice),
        (&["minimax"], Minimax),
        (&["opencode zen"], Opencode),
        (&["cohere"], Cohere),
        (&["nebius"], Nebius),
        (&["chutes"], Chutes),
        (&["featherless"], Featherless),
        (&["poe"], Poe),
        (&["friendliai"], Friendli),
        (&["zhipu ai"], Zhipu),
        (&["inception"], Inception),
        (&["inference.net"], Inference),
        (&["stepfun"], Stepfun),
        (&["xiaomi mimo"], Xiaomimimo),
        (&["modelscope"], Modelscope),
        (&["digitalocean"], Digitalocean),
        (&["baseten"], Baseten),
        (&["arcee ai"], Arcee),
        (&["longcat"], Longcat),
        (&["aimlapi"], Aimlapi),
        (&["llm gateway"], Llmgateway),
        (&["zenmux"], Zenmux),
        (&["io.net"], Ionet),
        (&["gmi cloud"], Gmicloud),
        (&["phala"], Phala),
        (&["crusoe"], Crusoe),
        (&["greenpt"], Greenpt),
        (&["qiniu"], Qiniu),
        (&["volcengine"], Volcengine),
        (&["w&b inference"], Wandb),
        (&["tencent coding"], Tencentcloud),
        (&["groq"], Groq),
        (&["kimi", "moonshot"], Kimi),
        (&["z.ai", "glm-"], Zai),
        (&["nvidia"], Nvidia),
        (&["cerebras"], Cerebras),
        (&["together"], Together),
        (&["fireworks"], Fireworks),
        (&["deepinfra"], DeepInfra),
        (&["siliconflow"], SiliconFlow),
        (&["sambanova"], SambaNova),
        (&["novita"], Novita),
        (&["anthropic", "claude"], Claude),
        (&["qwen", "qwq"], Qwen),
        (&["deepseek"], DeepSeek),
        (
            &["mistral", "mixtral", "codestral", "devstral", "ministral"],
            Mistral,
        ),
        (&["meta-llama", "llama"], Meta),
        (&["xai", "x-ai", "grok"], Xai),
        (&["ollama"], Ollama),
        (&["openrouter"], OpenRouter),
        (&["antigravity"], Antigravity),
        (&["mahirouter"], MahiRouter),
    ] {
        if keys.iter().any(|key| slug.starts_with(key)) {
            return Some(logo);
        }
    }
    None
}
pub fn model(name: &str) -> Mark {
    if let Some(logo) = brand(name) {
        return logo;
    }

    MODELS.with_borrow(|m| m.get(name).copied().unwrap_or_else(|| EMBLEMS[index(name)]))
}
pub fn skill(name: &str) -> Mark {
    use Mark::*;
    match name {
        "Otomatis" => Compass,
        "Review kode" => Inspect,
        "Diagnosis bug" => Bug,
        "Privasi & keamanan" => Privacy,
        "Bersihkan AI slop" => Clean,
        "Rancang pengujian" => Test,
        "Arsitektur" => Structure,
        "Hemat RAM" => Memory,
        "Refaktor" => Refactor,
        "Dokumentasi" => Docs,
        "Aksesibilitas" => Access,
        "Catatan rapat" => Minutes,
        "Rencana rilis" => Release,
        "Rust" => Rust,
        "Data & SQL" => Data,
        "Ringkasan proyek" => Summary,
        "Skill" => Skill,
        _ => Extension,
    }
}
pub fn role(role: Role) -> Mark {
    match role {
        Role::Implementer => Mark::Coder,
        Role::Reviewer => Mark::Reviewer,
        Role::Arbiter => Mark::Arbiter,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn provider_artwork_is_distinct_and_uses_its_own_colors() {
        let mut unique = HashSet::new();
        for mark in Mark::PROVIDERS {
            let map = raster(*mark, WHITE.into_rgba8());
            assert!(
                map.pixels().iter().filter(|p| p.alpha() > 32).count() > 90,
                "empty {mark:?}"
            );
            assert_eq!(map.data(), raster(*mark, CORAL.into_rgba8()).data());
            assert!(unique.insert(map.take()));
        }
        assert!(::image::load_from_memory(MAHI_ROUTER).is_ok());
        assert_eq!(model("OpenAI/gpt-5-codex"), Mark::Codex);
        assert_eq!(model("google/gemini-3-flash"), Mark::Gemini);
        assert_eq!(model("claude-code"), Mark::Claude);
        assert_ne!(model("antigravity"), model("codex"));
    }
    #[test]
    fn models_exhaust_the_palette_before_repeating() {
        let names = (0..36).map(|n| format!("model-{n}")).collect::<Vec<_>>();
        set_models(names.iter().map(String::as_str));
        for block in names.chunks(12) {
            assert_eq!(
                block.iter().map(|s| model(s)).collect::<HashSet<_>>().len(),
                12
            );
        }
    }
    #[test]
    fn every_icon_has_distinct_visible_artwork() {
        let mut rendered = HashSet::new();
        for mark in Mark::ALL {
            let image = raster(*mark, WHITE.into_rgba8());
            let lit = image.pixels().iter().filter(|p| p.alpha() > 32).count();
            assert!(lit > 90, "empty artwork for {mark:?}");
            assert!(
                rendered.insert(image.take()),
                "duplicate artwork for {mark:?}"
            );
        }
        assert_eq!(
            Mark::ALL.len(),
            std::fs::read_dir(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/icons/studio"
            ))
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|s| s == "svg"))
            .count()
        );
    }
    #[test]
    fn unique_skill_artwork_and_palette() {
        let skills = mahistudio_harness::skills::SKILLS;
        let set: HashSet<_> = skills.iter().map(|(n, _)| skill(n)).collect();
        assert_eq!(set.len(), skills.len());
        assert!(!set.contains(&Mark::Extension));
        set_accent(CORAL);
        let original = raster(Mark::Skill, WHITE.into_rgba8());
        set_accent(AQUA);
        assert_ne!(
            original.data(),
            raster(Mark::Skill, WHITE.into_rgba8()).data()
        );
    }
}
