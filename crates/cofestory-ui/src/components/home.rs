use leptos::prelude::*;

use crate::app::Tab;

/// Landing dashboard with live counts and one-tap access to every screen.
#[component]
pub fn HomeView(
    recipes_count: Signal<usize>,
    notes_count: Signal<usize>,
    active_beans_count: Signal<usize>,
    equipment_count: Signal<usize>,
    on_navigate: Callback<Tab>,
    on_open_manual: Callback<()>,
    on_open_tutorial: Callback<()>,
) -> impl IntoView {
    let stat = move |tab: Tab, label: &'static str, count: Signal<usize>| {
        view! {
            <button type="button" class="home-stat" on:click=move |_| on_navigate.run(tab)>
                <span class="home-stat-value">{move || count.get()}</span>
                <span class="home-stat-label">{label}</span>
            </button>
        }
    };
    let nav_tile = move |tab: Tab, description: &'static str| {
        home_tile(
            tab.icon(),
            tab.label(),
            description,
            Callback::new(move |()| on_navigate.run(tab)),
        )
    };

    view! {
        <section class="home-view" aria-labelledby="home-title">
            <header class="page-header home-header">
                <div>
                    <h1 id="home-title">"CofeStory"</h1>
                    <p>"레시피부터 한 잔의 기록까지"</p>
                </div>
                <button
                    type="button"
                    class="btn help-btn"
                    aria-label="사용 매뉴얼 열기"
                    title="사용 매뉴얼"
                    on:click=move |_| on_open_manual.run(())
                >
                    "?"
                </button>
            </header>

            <div class="home-stats-grid" role="group" aria-label="등록 현황">
                {stat(Tab::Recipes, "레시피", recipes_count)}
                {stat(Tab::Notes, "브루잉 노트", notes_count)}
                {stat(Tab::Beans, "활성 원두", active_beans_count)}
                {stat(Tab::Equipment, "기물", equipment_count)}
            </div>

            <section class="home-section" aria-labelledby="home-brewing">
                <h2 id="home-brewing" class="home-section-title">"브루잉"</h2>
                <div class="home-grid">
                    {nav_tile(Tab::Recipes, "레시피 작성과 검색")}
                    {nav_tile(Tab::Timer, "실시간 푸어 가이드")}
                    {nav_tile(Tab::Notes, "추출 기록과 평가")}
                </div>
            </section>

            <section class="home-section" aria-labelledby="home-manage">
                <h2 id="home-manage" class="home-section-title">"관리"</h2>
                <div class="home-grid">
                    {nav_tile(Tab::Beans, "원두 정보와 보관")}
                    {nav_tile(Tab::Equipment, "그라인더 · 드리퍼 · 필터")}
                </div>
            </section>

            <section class="home-section" aria-labelledby="home-util">
                <h2 id="home-util" class="home-section-title">"유틸 · 설정"</h2>
                <div class="home-grid">
                    {nav_tile(Tab::FlavorWheel, "향미 표현 찾기")}
                    {nav_tile(Tab::Varieties, "품종 계통 살펴보기")}
                    {nav_tile(Tab::AiAssistant, "내 기록으로 대화하기")}
                    {nav_tile(Tab::Settings, "동기화 · 백업 · 테마")}
                    {home_tile("?", "사용 매뉴얼", "기능별 사용법", on_open_manual)}
                    {home_tile("▷", "튜토리얼 보기", "5단계로 둘러보기", on_open_tutorial)}
                </div>
            </section>
        </section>
    }
}

fn home_tile(
    icon: &'static str,
    title: &'static str,
    description: &'static str,
    on_select: Callback<()>,
) -> impl IntoView {
    view! {
        <button type="button" class="home-tile" on:click=move |_| on_select.run(())>
            <span class="home-tile-icon" aria-hidden="true">{icon}</span>
            <span class="home-tile-text">
                <span class="home-tile-title">{title}</span>
                <span class="home-tile-desc">{description}</span>
            </span>
        </button>
    }
}
