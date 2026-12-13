//! The catalog is compiled into the app. Discovery and inference share a base.
//! Portal links are only opened on request. They never receive the API key.
mod suggestions;
use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    pub name: &'static str,
    pub base: &'static str,
    pub portal: &'static str,
    aliases: &'static str,
}
const fn preset(
    name: &'static str,
    base: &'static str,
    portal: &'static str,
    aliases: &'static str,
) -> Preset {
    Preset {
        name,
        base,
        portal,
        aliases,
    }
}
pub const ALL: &[Preset] = &[
    preset(
        "MahiRouter",
        api::MAHI_CLOUD,
        "https://mahirouter.cv/docs.html",
        "langganan",
    ),
    preset(
        "OpenAI",
        "https://api.openai.com/v1",
        "https://platform.openai.com/api-keys",
        "chatgpt gpt codex",
    ),
    preset(
        "Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
        "https://aistudio.google.com/apikey",
        "google ai studio",
    ),
    preset(
        "Anthropic",
        "https://api.anthropic.com/v1",
        "https://platform.claude.com/settings/keys",
        "claude",
    ),
    preset(
        "DeepSeek",
        "https://api.deepseek.com/v1",
        "https://platform.deepseek.com/api_keys",
        "r1",
    ),
    preset(
        "OpenRouter",
        "https://openrouter.ai/api/v1",
        "https://openrouter.ai/settings/keys",
        "router",
    ),
    preset(
        "Groq",
        "https://api.groq.com/openai/v1",
        "https://console.groq.com/keys",
        "llama",
    ),
    preset(
        "Mistral",
        "https://api.mistral.ai/v1",
        "https://console.mistral.ai/api-keys",
        "codestral",
    ),
    preset(
        "xAI",
        "https://api.x.ai/v1",
        "https://console.x.ai/",
        "grok",
    ),
    preset(
        "Qwen · SG",
        "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
        "https://modelstudio.console.alibabacloud.com/",
        "alibaba dashscope singapore",
    ),
    preset(
        "Kimi",
        "https://api.moonshot.ai/v1",
        "https://platform.moonshot.ai/console/api-keys",
        "moonshot",
    ),
    preset(
        "Z.AI",
        "https://api.z.ai/api/paas/v4",
        "https://z.ai/manage-apikey/apikey-list",
        "glm zhipu",
    ),
    preset(
        "NVIDIA NIM",
        "https://integrate.api.nvidia.com/v1",
        "https://build.nvidia.com/",
        "build",
    ),
    preset(
        "Cerebras",
        "https://api.cerebras.ai/v1",
        "https://cloud.cerebras.ai/",
        "",
    ),
    preset(
        "Together AI",
        "https://api.together.ai/v1",
        "https://api.together.ai/settings/api-keys",
        "",
    ),
    preset(
        "DeepInfra",
        "https://api.deepinfra.com/v1/openai",
        "https://deepinfra.com/dash/api_keys",
        "",
    ),
    preset(
        "SiliconFlow",
        "https://api.siliconflow.com/v1",
        "https://cloud.siliconflow.com/",
        "siliconcloud",
    ),
    preset(
        "Fireworks AI",
        "https://api.fireworks.ai/inference/v1",
        "https://app.fireworks.ai/settings/users/api-keys",
        "",
    ),
    preset(
        "SambaNova",
        "https://api.sambanova.ai/v1",
        "https://cloud.sambanova.ai/",
        "",
    ),
    preset(
        "Novita AI",
        "https://api.novita.ai/v3/openai",
        "https://novita.ai/",
        "",
    ),
    preset(
        "Ollama Cloud",
        "https://ollama.com/v1",
        "https://ollama.com/settings/keys",
        "",
    ),
    preset(
        "Hugging Face",
        "https://router.huggingface.co/v1",
        "https://huggingface.co/settings/tokens",
        "hf inference",
    ),
    preset(
        "Vercel AI Gateway",
        "https://ai-gateway.vercel.sh/v1",
        "https://vercel.com/ai-gateway",
        "gateway",
    ),
    preset(
        "Venice",
        "https://api.venice.ai/api/v1",
        "https://venice.ai/settings/api",
        "",
    ),
    preset(
        "MiniMax",
        "https://api.minimax.io/v1",
        "https://platform.minimax.io/",
        "m2 m3",
    ),
    preset(
        "OpenCode Zen",
        "https://opencode.ai/inference/openai/v1",
        "https://opencode.ai/zen",
        "zen",
    ),
    preset(
        "Cohere",
        "https://api.cohere.ai/compatibility/v1",
        "https://dashboard.cohere.com/api-keys",
        "command",
    ),
    preset(
        "Nebius",
        "https://api.tokenfactory.nebius.com/v1",
        "https://tokenfactory.nebius.com/",
        "token factory",
    ),
    preset(
        "Chutes",
        "https://llm.chutes.ai/v1",
        "https://chutes.ai/",
        "",
    ),
    preset(
        "Featherless",
        "https://api.featherless.ai/v1",
        "https://featherless.ai/",
        "",
    ),
    preset(
        "Poe",
        "https://api.poe.com/v1",
        "https://poe.com/api_key",
        "quora",
    ),
    preset(
        "FriendliAI",
        "https://api.friendli.ai/serverless/v1",
        "https://suite.friendli.ai/",
        "serverless",
    ),
    preset(
        "Zhipu AI",
        "https://open.bigmodel.cn/api/paas/v4",
        "https://open.bigmodel.cn/",
        "glm bigmodel cn",
    ),
    preset(
        "Inception",
        "https://api.inceptionlabs.ai/v1",
        "https://docs.inceptionlabs.ai/get-started/models",
        "mercury",
    ),
    preset(
        "Inference.net",
        "https://api.inference.net/v1",
        "https://inference.net/models/",
        "",
    ),
    preset(
        "StepFun",
        "https://api.stepfun.com/v1",
        "https://platform.stepfun.com/docs/zh/overview/concept",
        "step cn",
    ),
    preset(
        "Xiaomi MiMo",
        "https://api.xiaomimimo.com/v1",
        "https://platform.xiaomimimo.com/#/docs",
        "xiaomi",
    ),
    preset(
        "ModelScope",
        "https://api-inference.modelscope.cn/v1",
        "https://modelscope.cn/docs/model-service/API-Inference/intro",
        "alibaba cn",
    ),
    preset(
        "DigitalOcean",
        "https://inference.do-ai.run/v1",
        "https://docs.digitalocean.com/products/gradient-ai-platform/details/models/",
        "gradient",
    ),
    preset(
        "Baseten",
        "https://inference.baseten.co/v1",
        "https://docs.baseten.co/inference/model-apis/overview",
        "",
    ),
    preset(
        "Arcee AI",
        "https://api.arcee.ai/api/v1",
        "https://docs.arcee.ai",
        "trinity",
    ),
    preset(
        "LongCat",
        "https://api.longcat.chat/openai",
        "https://longcat.chat/platform/docs/",
        "meituan",
    ),
    preset(
        "AIMLAPI",
        "https://api.aimlapi.com/v1",
        "https://docs.aimlapi.com",
        "ai ml api",
    ),
    preset(
        "LLM Gateway",
        "https://api.llmgateway.io/v1",
        "https://llmgateway.io/docs",
        "",
    ),
    preset(
        "ZenMux",
        "https://zenmux.ai/api/v1",
        "https://docs.zenmux.ai",
        "",
    ),
    preset(
        "io.net",
        "https://api.intelligence.io.solutions/api/v1",
        "https://io.net/docs/guides/intelligence/io-intelligence",
        "",
    ),
    preset(
        "GMI Cloud",
        "https://api.gmi-serving.com/v1",
        "https://docs.gmicloud.ai/inference-engine/api-reference/llm-api-reference",
        "",
    ),
    preset(
        "Phala",
        "https://inference.phala.com/v1",
        "https://docs.phala.com/phala-cloud/confidential-ai/confidential-model/confidential-ai-api",
        "",
    ),
    preset(
        "Crusoe",
        "https://api.inference.crusoecloud.com/v1",
        "https://docs.crusoe.ai/serverless-inference/overview/index.html",
        "",
    ),
    preset(
        "GreenPT",
        "https://api.greenpt.ai/v1",
        "https://docs.greenpt.ai",
        "",
    ),
    preset(
        "Qiniu",
        "https://api.qnaigc.com/v1",
        "https://developer.qiniu.com/aitokenapi",
        "",
    ),
    preset(
        "Volcengine",
        "https://ark.cn-beijing.volces.com/api/v3",
        "https://www.volcengine.com/docs/82379/1330310",
        "bytedance doubao ark",
    ),
    preset(
        "W&B Inference",
        "https://api.inference.wandb.ai/v1",
        "https://docs.coreweave.com/products/inference/serverless",
        "weights biases coreweave",
    ),
    preset(
        "Tencent Coding",
        "https://api.lkeap.cloud.tencent.com/coding/v3",
        "https://cloud.tencent.com/document/product/1772/128947",
        "lkeap hunyuan",
    ),
    preset(
        "Qwen · CN",
        "https://dashscope.aliyuncs.com/compatible-mode/v1",
        "https://www.alibabacloud.com/help/en/model-studio/models",
        "alibaba dashscope beijing",
    ),
    preset(
        "Qwen · US",
        "https://dashscope-us.aliyuncs.com/compatible-mode/v1",
        "https://www.alibabacloud.com/help/en/model-studio/models",
        "alibaba dashscope virginia",
    ),
    preset(
        "Qwen · HK",
        "https://cn-hongkong.dashscope.aliyuncs.com/compatible-mode/v1",
        "https://www.alibabacloud.com/help/en/model-studio/models",
        "alibaba dashscope hong kong",
    ),
    preset(
        "Qwen Coding",
        "https://coding-intl.dashscope.aliyuncs.com/v1",
        "https://www.alibabacloud.com/help/en/model-studio/coding-plan",
        "alibaba dashscope coding plan",
    ),
    preset(
        "Kimi · CN",
        "https://api.moonshot.cn/v1",
        "https://platform.moonshot.cn/",
        "moonshot",
    ),
    preset(
        "SiliconFlow · CN",
        "https://api.siliconflow.cn/v1",
        "https://cloud.siliconflow.cn/",
        "siliconcloud",
    ),
];
impl Preset {
    pub fn ids(self) -> &'static [&'static str] {
        suggestions::ids(self.host())
    }
    pub fn matches(self, query: &str) -> bool {
        let query = query.trim().to_ascii_lowercase();
        if query.is_empty() {
            return true;
        }
        [self.name, self.aliases, self.base]
            .iter()
            .any(|s| s.to_ascii_lowercase().contains(&query))
    }
    pub fn endpoint(self) -> String {
        format!("{}/chat/completions", self.base)
    }
    pub fn count(self, p: &Preferences) -> usize {
        let ep = self.endpoint();
        p.models
            .iter()
            .filter(|m| m.endpoint == ep && m.key.is_some())
            .count()
    }
    pub fn host(self) -> &'static str {
        self.base
            .trim_start_matches("https://")
            .split('/')
            .next()
            .unwrap_or_default()
    }
}
pub fn by_host(host: &str) -> Option<Preset> {
    ALL.iter().copied().find(|p| p.host() == host)
}
#[derive(Default)]
pub struct Picker {
    pub page: usize,
    pub builtin: bool,
    pub query: String,
    pub saved_only: bool,
    pub selected: Option<Preset>,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_are_unique_https_destinations() -> Result<()> {
        let mut secrets = std::collections::BTreeSet::new();
        for p in ALL {
            assert_eq!(normalized_endpoint(p.base)?, p.endpoint());
            assert_eq!(origin(&p.endpoint(), true)?, [p.host()]);
            assert!(origin(&p.endpoint(), false).is_err());
            assert!(secrets.insert(key_name(&p.endpoint())));
            assert_eq!(by_host(p.host()), Some(*p));
            assert!(p.portal.starts_with("https://"));
            if p.base != api::MAHI_CLOUD {
                assert!(!p.ids().is_empty(), "{}", p.name);
            }
            assert!(
                p.ids()
                    .iter()
                    .all(|id| id.len() <= 200 && !id.chars().any(char::is_control))
            );
        }
        assert_eq!(
            ALL.iter().find(|p| p.matches(" Claude ")).unwrap().name,
            "Anthropic"
        );
        assert_eq!(ALL.iter().find(|p| p.matches("GROK")).unwrap().name, "xAI");
        Ok(())
    }
    #[test]
    fn account_and_key_are_independent() {
        let mut s = Settings::default();
        let openrouter = by_host("openrouter.ai").unwrap();
        s.prefs.models.push(Model {
            id: "model".into(),
            endpoint: "account://openrouter/xyz".into(),
            key: Some("not-api".into()),
        });
        assert_eq!(openrouter.count(&s.prefs), 0);
        s.choose_api(Some(openrouter));
        s.key = Zeroizing::new("test-only".to_string());
        s.choose_api(by_host("api.groq.com"));
        assert!(s.key.is_empty());
        assert!(!s.prefs.internet);
        assert_eq!(s.prefs.models.len(), 1);
    }
}
