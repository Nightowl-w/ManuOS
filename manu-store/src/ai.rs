//! Curated AI catalog: assistants, local runners, local models (via Ollama), coding tools, creative tools, security tools.
//! Ids are winget package ids, or `ollama:<model>` for models pulled with Ollama.

pub struct Entry {
    /// Comma separated category tags (an entry can live in several categories).
    pub tags: &'static str,
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    /// Website used to look up the icon.
    pub site: &'static str,
}

pub const CATEGORIES: [&str; 9] = [
    "All", "Chat", "Local runners", "Local models", "Uncensored", "Coding", "Image & Video", "Voice", "Security & Hacking",
];

macro_rules! a {
    ($t:expr, $id:expr, $n:expr, $d:expr, $s:expr) => {
        Entry { tags: $t, id: $id, name: $n, desc: $d, site: $s }
    };
}

pub static ENTRIES: &[Entry] = &[
    // Chat assistants
    a!("Chat", "OpenAI.ChatGPT", "ChatGPT", "OpenAI's assistant as a desktop app", "chatgpt.com"),
    a!("Chat", "Anthropic.Claude", "Claude", "Anthropic's assistant for writing, analysis and code", "claude.ai"),
    a!("Chat", "Google.GeminiDesktop", "Gemini", "Google's assistant on your desktop", "gemini.google.com"),
    a!("Chat", "Perplexity.Comet", "Comet", "Perplexity's AI-first browser", "perplexity.ai"),
    a!("Chat", "Bin-Huang.Chatbox", "Chatbox", "One chat window for many AI providers and local models", "chatboxai.app"),
    a!("Chat", "kangfenmao.CherryStudio", "Cherry Studio", "Multi-model AI chat client with assistants and knowledge", "cherry-ai.com"),
    a!("Chat", "AI-Shifu.ChatALL", "ChatALL", "Ask many AI bots the same question at once", "github.com/ai-shifu"),
    // Local runners
    a!("Local runners,Uncensored", "Ollama.Ollama", "Ollama", "Run open LLMs locally. Needed for the models below", "ollama.com"),
    a!("Local runners,Uncensored", "ElementLabs.LMStudio", "LM Studio", "Discover, download and chat with local models", "lmstudio.ai"),
    a!("Local runners,Uncensored", "Jan.Jan", "Jan", "Open-source ChatGPT alternative that runs offline", "jan.ai"),
    a!("Local runners,Uncensored", "nomic.gpt4all", "GPT4All", "Private local chat with open models, no GPU needed", "nomic.ai"),
    a!("Local runners,Uncensored", "CloudStack.Msty", "Msty", "Simple local and online model chat with no setup", "msty.ai"),
    a!("Local runners,Uncensored", "AhoyLabs.BackyardAI", "Backyard AI", "Character chat running on local models", "backyard.ai"),
    a!("Local runners", "OpenWebUI.OpenWebUI", "Open WebUI", "Self-hosted ChatGPT-style interface for Ollama", "openwebui.com"),
    // Local models (pulled with Ollama)
    a!("Local models", "ollama:llama3.2", "Llama 3.2", "Meta's small, fast general model (~2 GB)", "ollama.com"),
    a!("Local models", "ollama:mistral", "Mistral 7B", "Strong general-purpose 7B model (~4 GB)", "ollama.com"),
    a!("Local models", "ollama:gemma3", "Gemma 3", "Google's open model with good multilingual skills (~3 GB)", "ollama.com"),
    a!("Local models", "ollama:phi4", "Phi-4", "Microsoft's 14B reasoning model (~9 GB)", "ollama.com"),
    a!("Local models", "ollama:deepseek-r1", "DeepSeek R1", "Open reasoning model that shows its thinking (~5 GB)", "ollama.com"),
    a!("Local models,Coding", "ollama:qwen2.5-coder", "Qwen 2.5 Coder", "Code-focused model for completion and fixes (~5 GB)", "ollama.com"),
    a!("Local models", "ollama:llava", "LLaVA", "Vision model that can describe images (~5 GB)", "ollama.com"),
    // Uncensored local models
    a!("Local models,Uncensored", "ollama:dolphin-mistral", "Dolphin Mistral", "Uncensored Mistral 7B fine-tune (~4 GB)", "ollama.com"),
    a!("Local models,Uncensored", "ollama:dolphin-llama3", "Dolphin Llama 3", "Uncensored Llama 3 8B fine-tune (~5 GB)", "ollama.com"),
    a!("Local models,Uncensored", "ollama:dolphin3", "Dolphin 3", "Latest Dolphin: steerable, uncensored 8B (~5 GB)", "ollama.com"),
    a!("Local models,Uncensored", "ollama:hermes3", "Hermes 3", "Nous Research model with minimal refusals (~5 GB)", "ollama.com"),
    a!("Local models,Uncensored", "ollama:llama2-uncensored", "Llama 2 Uncensored", "Classic uncensored Llama 2 7B (~4 GB)", "ollama.com"),
    a!("Local models,Uncensored", "ollama:wizard-vicuna-uncensored", "Wizard Vicuna Uncensored", "Uncensored WizardLM/Vicuna 7B (~4 GB)", "ollama.com"),
    // Coding
    a!("Coding", "Anysphere.Cursor", "Cursor", "AI-first code editor", "cursor.com"),
    a!("Coding", "Codeium.Windsurf", "Windsurf", "Agentic AI code editor", "windsurf.com"),
    a!("Coding", "ZedIndustries.Zed", "Zed", "Fast editor with built-in AI assistant", "zed.dev"),
    a!("Coding", "Anthropic.ClaudeCode", "Claude Code", "Agentic coding assistant in your terminal", "claude.ai"),
    a!("Coding", "OpenAI.Codex", "Codex CLI", "OpenAI's coding agent for the terminal", "openai.com"),
    a!("Coding", "GitHub.Copilot", "GitHub Copilot CLI", "Copilot in your command line", "github.com/features/copilot"),
    a!("Coding", "Anomaly.OpenCode", "OpenCode", "Open-source terminal coding agent for any model", "opencode.ai"),
    a!("Coding", "TabbyML.Tabby", "Tabby", "Self-hosted AI code completion", "tabby.tabbyml.com"),
    a!("Coding", "Warp.Warp", "Warp", "Terminal with AI command help", "warp.dev"),
    a!("Coding", "danielmiessler.Fabric", "Fabric", "Open-source framework of AI prompts for everyday tasks", "github.com/danielmiessler"),
    // Image & video
    a!("Image & Video", "Comfy.ComfyUI-Desktop", "ComfyUI", "Node-based Stable Diffusion image and video workflows", "comfy.org"),
    a!("Image & Video", "InvokeAI,Inc.InvokeCommunityEdition", "Invoke", "Creative suite for Stable Diffusion and Flux", "invoke.com"),
    a!("Image & Video", "Upscayl.Upscayl", "Upscayl", "AI image upscaler that runs locally", "upscayl.org"),
    a!("Image & Video", "pinokiocomputer.pinokio", "Pinokio", "One-click launcher for AI apps and models", "pinokio.computer"),
    // Voice
    a!("Voice", "ChidiWilliams.Buzz", "Buzz", "Offline speech-to-text and transcription with Whisper", "github.com/chidiwilliams"),
    // Security & hacking
    a!("Security & Hacking", "OffSec.KaliLinux", "Kali Linux", "Penetration-testing distribution for WSL", "kali.org"),
    a!("Security & Hacking", "PortSwigger.BurpSuite.Community", "Burp Suite Community", "Web security testing proxy", "portswigger.net"),
    a!("Security & Hacking", "Insecure.Nmap", "Nmap", "Network discovery and security scanner", "nmap.org"),
    a!("Security & Hacking", "WiresharkFoundation.Wireshark", "Wireshark", "Network protocol analyzer", "wireshark.org"),
];

pub fn find(id: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.id.eq_ignore_ascii_case(id))
}

pub fn site_for(id: &str) -> Option<&'static str> {
    find(id).map(|e| e.site)
}

/// A short notice shown above some categories.
pub fn notice(category: &str) -> Option<&'static str> {
    match category {
        "Uncensored" => Some("Uncensored models have no built-in safety filters. You are responsible for what you create and how you use them."),
        "Security & Hacking" => Some("Only test systems you own or have written permission to test."),
        "Local models" => Some("Models download through Ollama. Install Ollama first (see Local runners)."),
        _ => None,
    }
}

pub fn in_category(e: &Entry, category: &str) -> bool {
    category == "All" || e.tags.split(',').any(|t| t == category)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_consistent() {
        let mut seen = std::collections::HashSet::new();
        for e in ENTRIES {
            assert!(seen.insert(e.id.to_lowercase()), "duplicate id {}", e.id);
            for t in e.tags.split(',') {
                assert!(CATEGORIES.contains(&t), "unknown tag {t} on {}", e.id);
            }
        }
        assert!(ENTRIES.iter().any(|e| in_category(e, "Uncensored") && e.id.starts_with("ollama:")));
        assert!(ENTRIES.iter().any(|e| in_category(e, "Security & Hacking")));
    }
}
