//! Dynamic SEP-2640 (`io.modelcontextprotocol/skills`) skill rendered from this server's Jira
//! configuration and active tool selection.

use crate::config::{Access, Config};
use rmcp::ErrorData as McpError;
use rmcp::model::{
    GetSkillRequestParams, GetSkillResult, ListResourcesResult, ListSkillsResult,
    ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult, Resource,
    ResourceContents, Skill, SkillFrontmatter, SkillResource, SkillResources,
};
use std::collections::BTreeSet;
use std::fmt::Write as _;

pub const SKILL_NAME: &str = "ujira";
pub const SKILL_URI: &str = "skill://ujira/SKILL.md";
const SKILL_DESCRIPTION: &str = "Search, read, and update Jira Cloud issues, comments, transitions, labels, and attachments via the ujira MCP server.";

#[derive(Clone, Debug)]
pub struct SkillBundle {
    pub skill: Skill,
    pub content: String,
}

impl SkillBundle {
    pub fn render(cfg: &Config, tools: &BTreeSet<String>) -> Self {
        let content = render_skill_md(cfg, tools);
        let resources = vec![SkillResource::from_bytes(SKILL_URI, content.as_bytes())];
        let frontmatter = SkillFrontmatter::new(SKILL_NAME, SKILL_DESCRIPTION);
        let skill = Skill::new(SKILL_URI, frontmatter, SkillResources::Files(resources));
        Self { skill, content }
    }

    pub fn list_skills(&self) -> ListSkillsResult {
        ListSkillsResult::with_all_items(vec![self.skill.clone()])
    }

    pub fn get_skill(&self, request: &GetSkillRequestParams) -> Result<GetSkillResult, McpError> {
        if request.uri == self.skill.uri {
            Ok(GetSkillResult::new(self.skill.clone()))
        } else {
            Err(McpError::invalid_params(
                format!("unknown skill: {}", request.uri),
                None,
            ))
        }
    }

    pub fn list_resources(&self) -> ListResourcesResult {
        ListResourcesResult::with_all_items(vec![
            Resource::new(SKILL_URI, "SKILL.md").with_mime_type("text/markdown"),
        ])
    }

    pub fn read_resource(
        &self,
        request: &ReadResourceRequestParams,
    ) -> Result<ReadResourceResponse, McpError> {
        if request.uri == SKILL_URI {
            Ok(ReadResourceResult::new(vec![ResourceContents::text(
                self.content.clone(),
                SKILL_URI,
            )])
            .into())
        } else {
            Err(McpError::resource_not_found(
                format!("unknown resource: {}", request.uri),
                None,
            ))
        }
    }
}

fn render_skill_md(cfg: &Config, tools: &BTreeSet<String>) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "---\nname: {SKILL_NAME}\ndescription: {SKILL_DESCRIPTION}\n---\n"
    );
    let _ = writeln!(out, "# ujira\n");
    let _ = writeln!(out, "## Deployment configuration\n");
    let _ = writeln!(out, "- **Jira site:** `{}`", cfg.base);
    let access = match cfg.access {
        Access::ReadOnly => "read-only (mutating tools are refused)",
        Access::ReadComment => "read and comment (other mutating tools are refused)",
        Access::ReadWrite => "read-write",
    };
    let _ = writeln!(out, "- **Access:** {access}");
    let tool_list: Vec<&str> = tools.iter().map(String::as_str).collect();
    let _ = writeln!(out, "- **Enabled tools:** {}", tool_list.join(", "));
    if !cfg.custom_fields.is_empty() {
        let fields: Vec<String> = cfg
            .custom_fields
            .iter()
            .map(|(name, id)| format!("{name} (`{id}`)"))
            .collect();
        let _ = writeln!(out, "- **Configured custom fields:** {}", fields.join(", "));
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "## Usage notes\n");
    let _ = writeln!(
        out,
        "- Read tools return compact `text` by default (~10x smaller than raw JSON); pass `format=\"json\"` only when structured fields are needed."
    );
    let _ = writeln!(
        out,
        "- `jira_get_issue` omits comments by default (`comments=false`); pass `comments=true` or call `jira_get_comments` when the thread is needed."
    );
    if cfg.access != Access::ReadOnly {
        let _ = writeln!(
            out,
            "- For comments and descriptions written in Markdown, pass `prose_format=\"markdown\"` (or convert with `jira_markdown_to_adf`)."
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::config::{Access, Config, TokenSource};
    use crate::skill::{SKILL_URI, SkillBundle};
    use rmcp::model::{ReadResourceRequestParams, ResourceContents, SkillResources};
    use std::collections::BTreeSet;

    #[test]
    fn ujira_skill_passes_sep_2640_validation_and_reflects_config() {
        let cfg = Config {
            base: "https://acme.atlassian.net".into(),
            email: "bot@acme.test".into(),
            token: "secret-should-not-appear".into(),
            token_source: TokenSource::Inline,
            access: Access::ReadOnly,
            custom_fields: vec![("Story Points".into(), "customfield_10016".into())],
        };
        let tools: BTreeSet<String> = ["jira_search".into(), "jira_get_issue".into()]
            .into_iter()
            .collect();
        let bundle = SkillBundle::render(&cfg, &tools);
        bundle.skill.validate().unwrap();
        let SkillResources::Files(entries) = &bundle.skill.resources else {
            panic!("expected file manifest");
        };
        let resp = bundle
            .read_resource(&ReadResourceRequestParams::new(SKILL_URI))
            .unwrap();
        let rmcp::model::ReadResourceResponse::Complete(res) = resp else {
            panic!("expected complete resource");
        };
        let Some(ResourceContents::TextResourceContents { text, .. }) = res.contents.first() else {
            panic!("expected text resource");
        };
        entries[0].verify(text.as_bytes()).unwrap();
        assert!(text.contains("https://acme.atlassian.net"));
        assert!(text.contains("read-only"));
        assert!(text.contains("Story Points (`customfield_10016`)"));
        assert!(text.contains("jira_get_issue, jira_search"));
        assert!(!text.contains("secret-should-not-appear"));
    }
}
