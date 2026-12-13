//! Unified single-process Apple Silicon GPU task queue, resident HTTP/MCP daemon, and stdio MCP proxy.

pub mod http_server;
pub mod schema;
pub mod stdio_proxy;
mod task_actions;
pub mod task_queue;

pub use http_server::serve_daemon;
pub use schema::{
    default_models_dir, default_plugin_cache_dir, install_user_generator, mcp_tools_schema,
    uninstall_user_generator, DEFAULT_DAEMON_HOST, DEFAULT_DAEMON_PORT, PLUGIN_ID, PLUGIN_VERSION,
};
pub use stdio_proxy::run_mcp_stdio_proxy;
