mod app;
mod config;
mod dnd;
mod screens;
mod theme;
mod vault;
mod widgets;

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::builder()
                .with_default_directive(tracing::level_filters::LevelFilter::INFO.into())
                .from_env_lossy(),
        )
        .init();

    iced::application(app::boot, app::update, app::view)
        .subscription(app::subscription)
        .title("LibreCrate")
        .theme(app::theme)
        .exit_on_close_request(false)
        .run()
}
