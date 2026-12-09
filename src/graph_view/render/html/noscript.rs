//! `<noscript>` fallback block that restates the dependency graph verbatim as
//! Graphviz DOT, keeping the page fully functional with JavaScript disabled.

use std::io::Write;

use crate::graph_view::GraphView;
use crate::graph_view::render::{GraphRenderError, GraphRenderer};
use crate::graph_view::render_dot::DotRenderer;

use super::escape::{EscapeTextWriter, escape_text};

/// Write the `<noscript>` block restating the graph as DOT source.
///
/// The embedded DOT is escaped as it streams into `sink`, so the page never
/// holds a complete DOT copy or its escaped form before the bounded sink sees
/// the bytes.
///
/// # Errors
///
/// Returns an error when writing fails.
pub(super) fn write_noscript(
    sink: &mut dyn Write,
    view: &GraphView,
    notice: &str,
) -> Result<(), GraphRenderError> {
    writeln!(sink, "  <noscript>")?;
    writeln!(sink, "    <p>{}</p>", escape_text(notice))?;
    writeln!(sink, "    <pre><code>")?;
    {
        let mut escaped = EscapeTextWriter::new(sink);
        DotRenderer::new().render(view, &mut escaped)?;
    }
    writeln!(sink, "</code></pre>")?;
    writeln!(sink, "  </noscript>")?;
    Ok(())
}
