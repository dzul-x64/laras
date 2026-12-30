use zed_extension_api::{
    self as zed,
    lsp::{Completion, CompletionKind, Symbol, SymbolKind},
    settings::LspSettings,
    CodeLabel, CodeLabelSpan, Command, LanguageServerId, Result, Worktree,
};

struct LarasExtension;

impl LarasExtension {
    fn resolve_binary(
        &self,
        worktree: &Worktree,
    ) -> Result<(String, Vec<String>, Vec<(String, String)>)> {
        let mut args: Vec<String> = Vec::new();
        let (platform, _) = zed::current_platform();
        let env = match platform {
            zed::Os::Mac | zed::Os::Linux => worktree.shell_env(),
            zed::Os::Windows => Vec::new(),
        };

        if let Ok(lsp_settings) = LspSettings::for_worktree("laras-lsp", worktree) {
            if let Some(binary) = lsp_settings.binary {
                if let Some(custom_args) = binary.arguments {
                    args = custom_args;
                }
                if let Some(path) = binary.path {
                    return Ok((path, args, env));
                }
            }
        }

        let path = worktree
            .which("laras-lsp")
            .or_else(|| worktree.which("laras-lsp.exe"))
            .ok_or_else(|| {
                "laras-lsp not found on PATH; configure lsp.laras-lsp.binary.path in Zed settings.json"
                    .to_string()
            })?;

        Ok((path, args, env))
    }
}

impl zed::Extension for LarasExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        _language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        let (command, args, env) = self.resolve_binary(worktree)?;
        Ok(Command { command, args, env })
    }

    fn language_server_initialization_options(
        &mut self,
        _language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Option<zed::serde_json::Value>> {
        let options = LspSettings::for_worktree("laras-lsp", worktree)
            .ok()
            .and_then(|s| s.initialization_options);
        Ok(options)
    }

    fn language_server_workspace_configuration(
        &mut self,
        _language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Option<zed::serde_json::Value>> {
        let settings = LspSettings::for_worktree("laras-lsp", worktree)
            .ok()
            .and_then(|s| s.settings);
        Ok(settings)
    }

    fn label_for_completion(
        &self,
        _language_server_id: &LanguageServerId,
        completion: Completion,
    ) -> Option<CodeLabel> {
        let label = completion.label;
        let len = label.len();
        let highlight_name = match completion.kind? {
            CompletionKind::Function | CompletionKind::Method => "function",
            CompletionKind::Struct | CompletionKind::Enum | CompletionKind::Interface | CompletionKind::TypeParameter => "type",
            CompletionKind::Constant | CompletionKind::EnumMember => "constant",
            CompletionKind::Keyword => "keyword",
            CompletionKind::Variable | CompletionKind::Field => "variable",
            _ => return None,
        };
        Some(CodeLabel {
            spans: vec![CodeLabelSpan::literal(
                label.clone(),
                Some(highlight_name.to_string()),
            )],
            code: label,
            filter_range: (0..len).into(),
        })
    }

    fn label_for_symbol(
        &self,
        _language_server_id: &LanguageServerId,
        symbol: Symbol,
    ) -> Option<CodeLabel> {
        let name = symbol.name;
        let len = name.len();
        let prefix = match symbol.kind {
            SymbolKind::Function | SymbolKind::Method => "fn ",
            SymbolKind::Constant => "const ",
            SymbolKind::Struct | SymbolKind::Enum | SymbolKind::Interface => "type ",
            _ => return None,
        };
        let code = format!("{prefix}{name}");
        Some(CodeLabel {
            spans: vec![CodeLabelSpan::code_range(prefix.len()..code.len())],
            code,
            filter_range: (0..len).into(),
        })
    }
}

zed::register_extension!(LarasExtension);
