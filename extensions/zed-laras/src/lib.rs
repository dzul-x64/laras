use zed_extension_api::{self as zed, Command, LanguageServerId, Result, Worktree};

struct LarasExtension;

impl zed::Extension for LarasExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        _language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        // Pure host glue: locate the installed native `laras-lsp` binary.
        // Zero compiler or language logic lives in this adapter.
        let path = worktree
            .which("laras-lsp")
            .or_else(|| worktree.which("laras-lsp.exe"))
            .ok_or_else(|| {
                "laras-lsp not found on PATH; configure lsp.laras-lsp.binary.path in Zed settings.json"
                    .to_string()
            })?;

        Ok(Command {
            command: path,
            args: Vec::new(),
            env: Default::default(),
        })
    }
}

zed::register_extension!(LarasExtension);
