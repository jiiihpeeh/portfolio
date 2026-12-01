use leptos::prelude::*;
use portfolio_shared::{Project, SiteContent};

#[derive(Clone, Copy)]
pub struct SiteCtx(pub RwSignal<SiteContent>);

#[derive(Clone, Copy)]
pub struct ProjectsCtx(pub RwSignal<Vec<Project>>);

pub fn use_site() -> SiteCtx {
    expect_context::<SiteCtx>()
}

pub fn use_projects() -> ProjectsCtx {
    expect_context::<ProjectsCtx>()
}
