//! The names the person reads for the agents that connect.
//!
//! An agent introduces itself with the name of its client program, which is often a package
//! name ("claude-code", "codex-mcp-client"). Known clients are called by their product names;
//! others keep the name they gave, and an agent that gave none is "An agent".

use rg_i18n::tr;

/// Product names of known clients, by the start of the name they introduce themselves with,
/// written lowercase with letters and digits only. Longer starts come first.
const KNOWN_CLIENTS: &[(&str, &str)] = &[
    ("claudecode", "Claude Code"),
    ("claudeai", "Claude"),
    ("claudedesktop", "Claude"),
    ("claude", "Claude"),
    ("codex", "Codex"),
    ("cursor", "Cursor"),
    ("windsurf", "Windsurf"),
    ("geminicli", "Gemini CLI"),
    ("gemini", "Gemini"),
    ("githubcopilot", "GitHub Copilot"),
    ("copilot", "GitHub Copilot"),
    ("visualstudiocode", "VS Code"),
    ("vscode", "VS Code"),
    ("zed", "Zed"),
    ("cline", "Cline"),
    ("roocode", "Roo Code"),
    ("continue", "Continue"),
    ("goose", "Goose"),
    ("opencode", "opencode"),
    ("chatgpt", "ChatGPT"),
    ("openai", "ChatGPT"),
    ("lmstudio", "LM Studio"),
    ("jetbrains", "JetBrains AI"),
    ("junie", "Junie"),
];

/// The name the person reads for an agent that introduced itself as `client`: a known client's
/// product name, else the name as given, else "An agent" (in the interface language) when it
/// gave none.
pub fn agent_name(client: &str) -> String {
    let client = client.trim();
    if client.is_empty() {
        return tr("An agent").into_owned();
    }
    let folded: String = client
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    KNOWN_CLIENTS
        .iter()
        .find(|(start, _)| folded.starts_with(start))
        .map_or_else(|| client.to_owned(), |(_, name)| (*name).to_owned())
}

#[cfg(test)]
mod tests {
    use super::agent_name;

    #[test]
    fn known_clients_are_called_by_their_product_names() {
        assert_eq!(agent_name("claude-code"), "Claude Code");
        assert_eq!(agent_name("codex-mcp-client"), "Codex");
        assert_eq!(agent_name("cursor-vscode"), "Cursor");
        assert_eq!(agent_name("Visual Studio Code"), "VS Code");
        assert_eq!(agent_name("claude-ai"), "Claude");
        assert_eq!(agent_name("gemini-cli-mcp-client"), "Gemini CLI");
    }

    #[test]
    fn another_client_keeps_its_name_and_one_without_a_name_is_an_agent() {
        assert_eq!(agent_name(" my-script "), "my-script");
        assert_eq!(agent_name(""), "An agent");
        assert_eq!(agent_name("   "), "An agent");
    }
}
