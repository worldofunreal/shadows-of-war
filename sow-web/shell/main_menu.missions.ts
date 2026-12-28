import { renderHudIcon } from "./sow-icons.ts";
import { asset, currencyAsset, esc, menuUi, send } from "./main_menu.core.ts";
import { skinIconAttributes, skinName } from "./main_menu.skins.ts";
import { render } from "./main_menu.shell.ts";
import type { MenuMission, MenuState } from "./main_menu.state.ts";

// Missions and Retention Funnel runtime logic and presentation.

export function resolveActiveMissions(state: MenuState | null): MenuMission[] {
    if (!state || !Array.isArray(state.missions)) return [];
    return state.first_run_onboarding_enabled === false
        ? state.missions.filter((mission) => mission.category !== "onboarding")
        : state.missions;
}

export function getActiveDirective(missions: MenuMission[]): MenuMission | null {
    // 1. Any ready-to-claim unlocked mission across all categories (onboarding, daily, weekly)
    const unclaimedOnboarding = missions.find((m) => !m.locked && m.category === "onboarding" && m.completed && !m.claimed);
    if (unclaimedOnboarding) return unclaimedOnboarding;
    const unclaimedDaily = missions.find((m) => !m.locked && m.category === "daily" && m.completed && !m.claimed);
    if (unclaimedDaily) return unclaimedDaily;
    const unclaimedWeekly = missions.find((m) => !m.locked && m.category === "weekly" && m.completed && !m.claimed);
    if (unclaimedWeekly) return unclaimedWeekly;

    // 2. Unlocked in-progress onboarding
    const inProgressOnboarding = missions.find((m) => !m.locked && m.category === "onboarding" && !m.completed);
    if (inProgressOnboarding) return inProgressOnboarding;

    // 3. Unlocked in-progress daily
    const inProgressDaily = missions.find((m) => !m.locked && m.category === "daily" && !m.completed);
    if (inProgressDaily) return inProgressDaily;

    // 4. Unlocked in-progress weekly
    const inProgressWeekly = missions.find((m) => !m.locked && m.category === "weekly" && !m.completed);
    if (inProgressWeekly) return inProgressWeekly;

    return null;
}

export function missionIconSvg(icon: string): string {
    switch (icon) {
        case "banner":
            return renderHudIcon("mission_banner", "sow-missions__glyph");
        case "shield":
            return renderHudIcon("council_defense", "sow-missions__glyph");
        case "tower":
            return renderHudIcon("mission_tower", "sow-missions__glyph");
        case "sword":
            return renderHudIcon("mission_sword", "sow-missions__glyph");
        case "swords":
            return renderHudIcon("council_attack", "sow-missions__glyph");
        case "rotation":
            return renderHudIcon("mission_rotation", "sow-missions__glyph");
        case "crosshair":
            return renderHudIcon("mission_crosshair", "sow-missions__glyph");
        case "team":
            return renderHudIcon("mission_team", "sow-missions__glyph");
        case "globe":
            return renderHudIcon("mission_globe", "sow-missions__glyph");
        case "crown":
            return renderHudIcon("mission_crown", "sow-missions__glyph");
        default:
            return renderHudIcon("mission_clock", "sow-missions__glyph");
    }
}

export function videoPlayIconSvg(): string {
    return renderHudIcon("mission_video", "sow-missions__video-icon");
}

export function swapIconSvg(): string {
    return renderHudIcon("mission_swap", "sow-missions__swap-icon");
}

export function arrowRightIconSvg(): string {
    return renderHudIcon("mission_arrow", "sow-missions__go-icon");
}

export function lockIconSvg(_size = 15): string {
    return renderHudIcon("mission_lock", "sow-missions__lock-icon");
}

function missionActionTooltipAttrs(actionTarget: string | undefined, missionId?: string): string {
    if (!actionTarget) return "";
    if (missionId === "onboarding_1_tutorial") {
        return (
            " data-sow-tooltip='" +
            esc(SOW_t("menu.campaign")) +
            "' data-sow-tooltip-icon='play' data-sow-tooltip-tone='gold'"
        );
    }
    const labels: Record<string, { text: string; icon: string; tone: string }> = {
        battle: { text: SOW_t("lobbies.matchmaking"), icon: "play", tone: "gold" },
        campaign_tactics: {
            text: SOW_t("menu.campaign"),
            icon: "play",
            tone: "gold",
        },
        ranked: { text: SOW_t("lobbies.ranked_1v1"), icon: "ranked", tone: "gold" },
        teams: { text: SOW_t("lobbies.teams_two"), icon: "play", tone: "gold" },
        coop: { text: SOW_t("lobbies.coop"), icon: "play", tone: "gold" },
        pve: { text: SOW_t("lobbies.coop"), icon: "play", tone: "gold" },
        hvn: { text: SOW_t("lobbies.coop"), icon: "play", tone: "gold" },
        hnv: { text: SOW_t("lobbies.coop"), icon: "play", tone: "gold" },
        ffa: { text: SOW_t("lobbies.free_for_all"), icon: "play", tone: "gold" },
    };
    const meta = labels[actionTarget] || {
        text: SOW_t("menu.heroes"),
        icon: "info",
        tone: "gold",
    };
    return (
        " data-sow-tooltip='" +
        esc(meta.text) +
        "' data-sow-tooltip-icon='" +
        meta.icon +
        "' data-sow-tooltip-tone='" +
        meta.tone +
        "'"
    );
}

function renderRewardPills(
    crowns: number,
    gems: number,
    baseClass: string,
    gemClass: string,
    iconPx: number,
    rewardSkinId?: string | null,
    state: MenuState | null = menuUi.state,
): string {
    let html = "";
    if (crowns > 0) {
        html +=
            "<span class='" +
            baseClass +
            "'><img src='" +
            esc(currencyAsset("crown")) +
            "' alt='' width='" +
            iconPx +
            "' height='" +
            iconPx +
            "'>+" +
            crowns +
            "</span>";
    }
    if (gems > 0) {
        html +=
            "<span class='" +
            baseClass +
            " " +
            gemClass +
            "'><img src='" +
            esc(currencyAsset("gem")) +
            "' alt='' width='" +
            iconPx +
            "' height='" +
            iconPx +
            "'>+" +
            gems +
            "</span>";
    }
    if (rewardSkinId) {
        const skin = state?.store?.skins?.find((item) => item.id === rewardSkinId);
        const name = skin
            ? skinName(skin)
            : SOW_t("store.skin_" + rewardSkinId) || rewardSkinId;
        const art = skin ? asset(skin.asset_path) : asset("gameplay/skins/" + rewardSkinId + ".svg");
        html +=
            "<span class='" +
            baseClass +
            " " +
            baseClass +
            "--skin' title='" +
            esc(name) +
            "'><img " +
            skinIconAttributes(rewardSkinId, art) +
            " alt='' width='" +
            iconPx +
            "' height='" +
            iconPx +
            "'>" +
            esc(name) +
            "</span>";
    }
    return html;
}

// Ad grants left today, as the server counts them. Zero hides every rewarded
// offer, so no video plays that the server would then refuse.
export function adGrantsLeft(): number {
    return Number(menuUi.state?.ad_grants_left) || 0;
}

export function isRewardedAdAvailable(): boolean {
    return (
        typeof window.SOW_portalRewardedAvailable === "function" &&
        window.SOW_portalRewardedAvailable() === true &&
        typeof window.SOW_portalRewardedBreak === "function" &&
        adGrantsLeft() > 0
    );
}

export function renderDirectiveCard(): string {
    const missions = resolveActiveMissions(menuUi.state);
    const directive = getActiveDirective(missions);
    if (!directive) {
        return (
            "<section class='sow-directive-card sow-directive-card--empty' data-command='open_missions' role='button' tabindex='0' aria-label='" +
            esc(SOW_t("missions.directive_view_all")) +
            "'>" +
            "<div class='sow-directive__footer'>" +
            "<span class='sow-directive__title'>" +
            esc(SOW_t("missions.directive_title")) +
            "</span>" +
            "<div class='sow-directive__actions'>" +
            "<button class='sow-directive__btn-view' type='button' data-command='open_missions'>" +
            esc(SOW_t("missions.directive_view_all")) +
            arrowRightIconSvg() +
            "</button>" +
            "</div>" +
            "</div>" +
            "</section>"
        );
    }

    const readyToClaim = directive.completed && !directive.claimed;
    const pct = Math.min(100, Math.round((Math.min(directive.progress, directive.target) / directive.target) * 100));
    const title = SOW_t(directive.title_key);
    const desc = SOW_t(directive.description_key);

    let actionMarkup = "";
    if (readyToClaim) {
        const canDouble =
            isRewardedAdAvailable() && (directive.crowns_reward > 0 || directive.gems_reward > 0);
        actionMarkup =
            "<div class='sow-directive__actions'>" +
            (canDouble
                ? "<button class='sow-directive__btn-double' type='button'" +
                  missionClaimDisabled(directive.id) +
                  " data-command='claim_mission_double' data-mission-id='" +
                  esc(directive.id) +
                  "'>" +
                  videoPlayIconSvg() +
                  " " +
                  esc(SOW_t("missions.claim_doubled")) +
                  "</button>"
                : "") +
            "<button class='sow-directive__btn-claim' type='button'" +
            missionClaimDisabled(directive.id) +
            " data-command='claim_mission' data-mission-id='" +
            esc(directive.id) +
            "'>" +
            esc(SOW_t("missions.claim")) +
            "</button>" +
            "</div>";
    } else {
        actionMarkup =
            "<div class='sow-directive__actions'>" +
            "<button class='sow-directive__btn-view' type='button' data-command='open_missions'>" +
            esc(SOW_t("missions.directive_view_all")) +
            arrowRightIconSvg() +
            "</button>" +
            "</div>";
    }

    const rewardsHtml = renderRewardPills(
        directive.crowns_reward,
        directive.gems_reward,
        "sow-directive__reward-pill",
        "sow-directive__reward-pill--gem",
        20,
        directive.reward_skin_id,
    );

    return (
        "<section class='sow-directive-card" +
        (readyToClaim ? " is-ready" : "") +
        "' data-command='open_missions' role='button' tabindex='0' aria-label='" +
        esc(SOW_t("missions.directive_title")) +
        "'>" +
        "<div class='sow-directive__head'>" +
        "<div class='sow-directive__title-row'>" +
        "<span class='sow-directive__icon' aria-hidden='true'>" +
        missionIconSvg(directive.icon) +
        "</span>" +
        "<h3 class='sow-directive__title'>" +
        esc(title) +
        "</h3>" +
        "</div>" +
        (readyToClaim
            ? "<span class='sow-directive__ready-badge'>" +
              esc(SOW_t("missions.directive_ready")) +
              "</span>"
            : "") +
        "</div>" +
        "<p class='sow-directive__desc'>" +
        esc(desc) +
        "</p>" +
        "<div class='sow-directive__progress-wrap'>" +
        "<div class='sow-directive__progress-bar'>" +
        "<div class='sow-directive__progress-fill' style='width:" +
        pct +
        "%;'></div>" +
        "</div>" +
        "<span class='sow-directive__progress-count'>" +
        Math.min(directive.progress, directive.target) +
        " / " +
        directive.target +
        "</span>" +
        "</div>" +
        "<div class='sow-directive__footer'>" +
        "<div class='sow-directive__rewards'>" +
        rewardsHtml +
        "</div>" +
        actionMarkup +
        "</div>" +
        "</section>"
    );
}

function formatDailyResetCountdown(): string {
    const now = new Date();
    const utcHours = now.getUTCHours();
    const utcMinutes = now.getUTCMinutes();
    const hoursRemaining = 23 - utcHours;
    const minsRemaining = 59 - utcMinutes;
    return `${hoursRemaining}h ${minsRemaining}m`;
}

function formatWeeklyResetCountdown(): string {
    const nowSecs = Math.floor(Date.now() / 1000);
    const offset = 144000; // server ROTATION_RESET_OFFSET_SECS: rotations reset Tuesday 08:00 UTC
    const period = 604800;
    const currentPeriod = Math.floor((nowSecs + offset) / period);
    const nextResetSecs = (currentPeriod + 1) * period - offset;
    const diffSecs = Math.max(0, nextResetSecs - nowSecs);
    const days = Math.floor(diffSecs / 86400);
    const hours = Math.floor((diffSecs % 86400) / 3600);
    const mins = Math.floor((diffSecs % 3600) / 60);
    if (days > 0) {
        return `${days}d ${hours}h`;
    }
    return `${hours}h ${mins}m`;
}

export function renderMissionsModal(): string {
    const onboardingEnabled = menuUi.state?.first_run_onboarding_enabled !== false;
    const activeTab = onboardingEnabled
        ? menuUi.activeMissionsTab || "onboarding"
        : menuUi.activeMissionsTab === "weekly"
          ? "weekly"
          : "daily";
    const missions = resolveActiveMissions(menuUi.state);
    const currentMissions = missions.filter((m) => m.category === activeTab);
    const onboardingTotal = missions.filter((m) => m.category === "onboarding");
    const onboardingCompleted = onboardingTotal.filter((m) => m.completed || m.claimed).length;
    const onboardingReady = onboardingTotal.filter((m) => !m.locked && m.completed && !m.claimed).length;
    const dailyTotal = missions.filter((m) => m.category === "daily");
    const dailyCompleted = dailyTotal.filter((m) => m.completed || m.claimed).length;
    const dailyReady = dailyTotal.filter((m) => !m.locked && m.completed && !m.claimed).length;
    const dailyLocked = dailyTotal.length > 0 && dailyTotal.every((m) => Boolean(m.locked));
    const weeklyTotal = missions.filter((m) => m.category === "weekly");
    const weeklyCompleted = weeklyTotal.filter((m) => m.completed || m.claimed).length;
    const weeklyReady = weeklyTotal.filter((m) => !m.locked && m.completed && !m.claimed).length;
    const weeklyLocked = weeklyTotal.length > 0 && weeklyTotal.every((m) => Boolean(m.locked));
    const totalReady = onboardingReady + dailyReady + weeklyReady;
    const tacticsUnlockTooltip =
        SOW_t("missions.unlock_after_tactics") ||
        "Finish Tactics in Campaign to unlock Daily & Weekly missions.";
    const tacticsUnlockBadge =
        SOW_t("missions.unlock_tactics_short") ||
        SOW_t("menu.campaign") ||
        "Tactics";

    const adAvailable = isRewardedAdAvailable();
    const state = menuUi.state;
    const isPeriodTab = activeTab === "daily" || activeTab === "weekly";
    const freeSwapsLeft =
        activeTab === "daily"
            ? Math.max(0, Number(state?.daily_free_swaps_left ?? 1 - Number(state?.daily_swaps_used || 0)))
            : activeTab === "weekly"
              ? Math.max(
                    0,
                    Number(state?.weekly_free_swaps_left ?? 1 - Number(state?.weekly_swaps_used || 0)),
                )
              : 0;
    const totalSwapsLeft =
        activeTab === "daily"
            ? Math.max(0, Number(state?.daily_total_swaps_left ?? 2 - Number(state?.daily_swaps_used || 0)))
            : activeTab === "weekly"
              ? Math.max(
                    0,
                    Number(state?.weekly_total_swaps_left ?? 2 - Number(state?.weekly_swaps_used || 0)),
                )
              : 0;
    const periodLocked =
        (activeTab === "daily" && dailyLocked) || (activeTab === "weekly" && weeklyLocked);

    const lockBanner = periodLocked
        ? "<div class='sow-missions__locked-banner'>" +
          "<span class='sow-missions__locked-banner-icon' aria-hidden='true'>" +
          lockIconSvg(16) +
          "</span>" +
          "<span class='sow-missions__locked-banner-copy'>" +
          esc(tacticsUnlockTooltip) +
          "</span>" +
          "<button class='sow-missions__btn-go sow-missions__btn-go--compact' type='button' data-command='mission_action' data-action-target='campaign_tactics'>" +
          esc(tacticsUnlockBadge) +
          arrowRightIconSvg() +
          "</button>" +
          "</div>"
        : "";

    const items = currentMissions.slice().sort(function (a, b) {
        return a.order - b.order;
    });

    const itemsMarkup = !items.length
        ? "<p class='sow-missions__empty'>" + esc(SOW_t("missions.empty_tab")) + "</p>"
        : items
              .map(function (m) {
                  const isLocked = Boolean(m.locked);
                  const pct = isLocked
                      ? 0
                      : Math.min(100, Math.round((Math.min(m.progress, m.target) / m.target) * 100));
                  const readyToClaim = !isLocked && m.completed && !m.claimed;
                  const isConfirmingSwap = menuUi.swapConfirmMissionId === m.id;
                  let actionHtml = "";

                  if (isLocked) {
                      if (periodLocked) {
                          actionHtml = "";
                      } else {
                          const lockLabel = SOW_t("missions.locked_prev_step");
                          actionHtml =
                              "<span class='sow-missions__locked-badge' tabindex='0' role='img' aria-label='" +
                              esc(lockLabel) +
                              "' data-sow-tooltip='" +
                              esc(lockLabel) +
                              "' data-sow-tooltip-icon='lock' data-sow-tooltip-tone='muted' data-sow-tooltip-placement='start' data-sow-tooltip-tap='true'>" +
                              lockIconSvg(15) +
                              "</span>";
                      }
                  } else if (m.claimed) {
                      actionHtml =
                          "<span class='sow-missions__claimed-badge'>" +
                          "✓ " +
                          esc(SOW_t("missions.claimed")) +
                          "</span>";
                  } else if (readyToClaim) {
                      actionHtml =
                          "<div class='sow-missions__item-actions'>" +
                          (adAvailable && (m.crowns_reward > 0 || m.gems_reward > 0)
                              ? "<button class='sow-missions__btn-double' type='button'" +
                                missionClaimDisabled(m.id) +
                                " data-command='claim_mission_double' data-mission-id='" +
                                esc(m.id) +
                                "'>" +
                                videoPlayIconSvg() +
                                " " +
                                esc(SOW_t("missions.claim_doubled")) +
                                "</button>"
                              : "") +
                          "<button class='sow-missions__btn-claim' type='button'" +
                          missionClaimDisabled(m.id) +
                          " data-command='claim_mission' data-mission-id='" +
                          esc(m.id) +
                          "'>" +
                          esc(SOW_t("missions.claim")) +
                          "</button>" +
                          "</div>";
                  } else {
                      const goBtn = m.action_target
                          ? "<button class='sow-missions__btn-go' type='button' data-command='mission_action' data-action-target='" +
                            esc(m.action_target) +
                            "' data-mission-id='" +
                            esc(m.id) +
                            "'" +
                            missionActionTooltipAttrs(m.action_target, m.id) +
                            ">" +
                            esc(SOW_t("missions.action_go")) +
                            arrowRightIconSvg() +
                            "</button>"
                          : "";
                      let swapBtn = "";
                      if (m.swappable) {
                          const quotaLabel =
                              totalSwapsLeft > 0
                                  ? SOW_t("missions.swaps_left", { count: totalSwapsLeft })
                                  : SOW_t("missions.swap_limit_reached");
                          if (freeSwapsLeft > 0) {
                              swapBtn =
                                  "<button class='sow-missions__btn-swap' type='button' data-command='request_swap_mission' data-mission-id='" +
                                  esc(m.id) +
                                  "' data-ad='false' data-sow-tooltip='" +
                                  esc(quotaLabel) +
                                  "' data-sow-tooltip-title='" +
                                  esc(SOW_t("missions.swap_free")) +
                                  "' data-sow-tooltip-icon='swap' data-sow-tooltip-tone='gold'>" +
                                  swapIconSvg() +
                                  "<span>" +
                                  esc(SOW_t("missions.swap")) +
                                  "</span></button>";
                          } else if (totalSwapsLeft > 0 && adAvailable) {
                              swapBtn =
                                  "<button class='sow-missions__btn-swap is-ad' type='button' data-command='request_swap_mission' data-mission-id='" +
                                  esc(m.id) +
                                  "' data-ad='true' data-sow-tooltip='" +
                                  esc(quotaLabel) +
                                  "' data-sow-tooltip-title='" +
                                  esc(SOW_t("missions.swap_ad")) +
                                  "' data-sow-tooltip-icon='swap' data-sow-tooltip-tone='gem'>" +
                                  videoPlayIconSvg() +
                                  "<span>" +
                                  esc(SOW_t("missions.swap_ad")) +
                                  "</span></button>";
                          }
                      }
                      actionHtml =
                          "<div class='sow-missions__item-actions'>" + swapBtn + goBtn + "</div>";
                  }

                  const itemRewardsHtml = renderRewardPills(
                      m.crowns_reward,
                      m.gems_reward,
                      "sow-missions__reward",
                      "sow-missions__reward--gem",
                      22,
                      m.reward_skin_id,
                  );

                  const swapConfirmHtml = isConfirmingSwap
                      ? "<div class='sow-missions__swap-confirm' role='alertdialog' aria-label='" +
                        esc(SOW_t("missions.swap_confirm_title")) +
                        "'>" +
                        "<div class='sow-missions__swap-confirm-copy'><strong>" +
                        esc(SOW_t("missions.swap_confirm_title")) +
                        "</strong><span>" +
                        esc(
                            SOW_t("missions.swap_confirm_body", {
                                progress: Math.min(m.progress, m.target),
                                target: m.target,
                            }),
                        ) +
                        "</span></div>" +
                        "<div class='sow-missions__swap-confirm-actions'>" +
                        "<button type='button' class='sow-missions__swap-keep' data-command='cancel_swap_mission'>" +
                        esc(SOW_t("missions.swap_keep")) +
                        "</button>" +
                        "<button type='button' class='sow-missions__swap-confirm-btn' data-command='confirm_swap_mission' data-mission-id='" +
                        esc(m.id) +
                        "' data-ad='" +
                        Boolean(menuUi.swapConfirmAd) +
                        "'>" +
                        esc(SOW_t("missions.swap_confirm_btn")) +
                        "</button>" +
                        "</div></div>"
                      : "";

                  return (
                      "<div class='sow-missions__item" +
                      (isLocked ? " is-locked" : "") +
                      (m.claimed ? " is-claimed" : "") +
                      (readyToClaim ? " is-ready" : "") +
                      "'>" +
                      "<div class='sow-missions__item-icon' aria-hidden='true'>" +
                      missionIconSvg(m.icon) +
                      "</div>" +
                      "<div class='sow-missions__item-details'>" +
                      "<div class='sow-missions__item-title-row'>" +
                      "<h4 class='sow-missions__item-title'>" +
                      esc(SOW_t(m.title_key)) +
                      "</h4>" +
                      "<div class='sow-missions__item-rewards'>" +
                      itemRewardsHtml +
                      "</div>" +
                      "</div>" +
                      "<p class='sow-missions__item-desc'>" +
                      esc(SOW_t(m.description_key)) +
                      "</p>" +
                      "<div class='sow-missions__item-progress-row'>" +
                      "<div class='sow-missions__item-bar'>" +
                      "<div class='sow-missions__item-bar-fill' style='width:" +
                      pct +
                      "%;'></div>" +
                      "</div>" +
                      "<span class='sow-missions__item-bar-text'>" +
                      Math.min(m.progress, m.target) +
                      " / " +
                      m.target +
                      "</span>" +
                      "</div>" +
                      swapConfirmHtml +
                      "</div>" +
                      "<div class='sow-missions__item-action-col'>" +
                      actionHtml +
                      "</div>" +
                      "</div>"
                  );
              })
              .join("");

    const onboardingTabMarkup = onboardingEnabled
        ? "<button type='button' role='tab' class='sow-missions__tab" +
          (activeTab === "onboarding" ? " is-active" : "") +
          (onboardingReady > 0 ? " has-ready" : "") +
          "' data-command='switch_missions_tab' data-missions-tab='onboarding' aria-selected='" +
          (activeTab === "onboarding" ? "true" : "false") +
          "'>" +
          "<span class='sow-missions__tab-label'>" +
          esc(SOW_t("missions.tab_onboarding")) +
          "</span>" +
          "<span class='sow-missions__tab-badge'>" +
          onboardingCompleted +
          "/" +
          onboardingTotal.length +
          "</span>" +
          "</button>"
        : "";

    const onboardingPct =
        onboardingTotal.length > 0
            ? Math.min(100, Math.round((onboardingCompleted / onboardingTotal.length) * 100))
            : 0;

    const swapQuotaHtml =
        isPeriodTab && !periodLocked
            ? "<span class='sow-missions__swap-quota'>" +
              swapIconSvg() +
              "<span>" +
              esc(
                  totalSwapsLeft > 0
                      ? SOW_t("missions.swaps_left", { count: totalSwapsLeft })
                      : SOW_t("missions.swap_limit_reached"),
              ) +
              "</span></span>"
            : "";

    const metaBarHtml =
        activeTab === "onboarding"
            ? "<div class='sow-missions__meta-bar sow-missions__meta-bar--progress'>" +
              "<div class='sow-missions__starter-bar'><div class='sow-missions__starter-fill' style='width:" +
              onboardingPct +
              "%;'></div></div>" +
              "<span class='sow-missions__starter-count'>" +
              onboardingCompleted +
              " / " +
              onboardingTotal.length +
              "</span>" +
              "</div>"
            : isPeriodTab && !periodLocked
              ? "<div class='sow-missions__meta-bar'>" +
                "<div class='sow-missions__reset-notice'>" +
                renderHudIcon("mission_clock", "sow-missions__meta-icon") +
                "<span>" +
                esc(
                    activeTab === "weekly"
                        ? SOW_t("missions.weekly_resets_in")
                        : SOW_t("missions.daily_resets_in"),
                ) +
                ": <strong>" +
                (activeTab === "weekly"
                    ? formatWeeklyResetCountdown()
                    : formatDailyResetCountdown()) +
                "</strong></span>" +
                "</div>" +
                swapQuotaHtml +
                "</div>"
              : "";

    return (
        "<div class='sow-menu__overlay sow-missions-backdrop' data-menu-overlay='missions'>" +
        "<section class='sow-menu__modal sow-missions-modal' role='dialog' aria-modal='true' aria-labelledby='sow-missions-title'>" +
        "<div class='sow-menu__modal-head'>" +
        "<div class='sow-missions__modal-title-group'>" +
        "<span class='sow-missions__modal-icon' aria-hidden='true'>" +
        missionIconSvg("banner") +
        "</span>" +
        "<h2 id='sow-missions-title'>" +
        esc(SOW_t("missions.missions_modal_title")) +
        "</h2>" +
        (totalReady > 0
            ? "<span class='sow-missions__header-ready' aria-label='" +
              esc(SOW_t("missions.directive_ready")) +
              "'>" +
              totalReady +
              "</span>"
            : "") +
        "</div>" +
        "<button class='sow-menu__icon-button sow-missions__close' type='button' data-command='close_missions' aria-label='" +
        esc(SOW_t("menu.close")) +
        "'>" + renderHudIcon("close", "sow-close-icon") + "</button>" +
        "</div>" +
        "<div class='sow-missions__tabs' role='tablist'>" +
        onboardingTabMarkup +
        "<button type='button' role='tab' class='sow-missions__tab" +
        (activeTab === "daily" ? " is-active" : "") +
        (dailyLocked ? " is-locked" : "") +
        (dailyReady > 0 ? " has-ready" : "") +
        "' data-command='switch_missions_tab' data-missions-tab='daily' aria-selected='" +
        (activeTab === "daily" ? "true" : "false") +
        "'" +
        (dailyLocked
            ? " data-sow-tooltip='" +
              esc(tacticsUnlockTooltip) +
              "' data-sow-tooltip-icon='lock' data-sow-tooltip-tone='gold' data-sow-tooltip-placement='bottom'"
            : "") +
        ">" +
        "<span class='sow-missions__tab-label'>" +
        esc(SOW_t("missions.tab_daily")) +
        "</span>" +
        (dailyLocked
            ? "<span class='sow-missions__tab-badge is-locked' aria-hidden='true'>" +
              lockIconSvg(11) +
              "</span>"
            : "<span class='sow-missions__tab-badge'>" +
              dailyCompleted +
              "/" +
              dailyTotal.length +
              "</span>") +
        "</button>" +
        "<button type='button' role='tab' class='sow-missions__tab" +
        (activeTab === "weekly" ? " is-active" : "") +
        (weeklyLocked ? " is-locked" : "") +
        (weeklyReady > 0 ? " has-ready" : "") +
        "' data-command='switch_missions_tab' data-missions-tab='weekly' aria-selected='" +
        (activeTab === "weekly" ? "true" : "false") +
        "'" +
        (weeklyLocked
            ? " data-sow-tooltip='" +
              esc(tacticsUnlockTooltip) +
              "' data-sow-tooltip-icon='lock' data-sow-tooltip-tone='gold' data-sow-tooltip-placement='bottom'"
            : "") +
        ">" +
        "<span class='sow-missions__tab-label'>" +
        esc(SOW_t("missions.tab_weekly")) +
        "</span>" +
        (weeklyLocked
            ? "<span class='sow-missions__tab-badge is-locked' aria-hidden='true'>" +
              lockIconSvg(11) +
              "</span>"
            : "<span class='sow-missions__tab-badge'>" +
              weeklyCompleted +
              "/" +
              weeklyTotal.length +
              "</span>") +
        "</button>" +
        "</div>" +
        "<div class='sow-missions__body'>" +
        metaBarHtml +
        lockBanner +
        "<div class='sow-missions__list'>" +
        itemsMarkup +
        "</div>" +
        "</div>" +
        "</section>" +
        "</div>"
    );
}

export type MissionClaimHandler = (mission: MenuMission, doubled: boolean) => void;

let missionClaimHandler: MissionClaimHandler | null = null;
const pendingMissionClaims = new Set<string>();
let lastMissionClaimResultId = 0;
let missionClaimAccountId: string | null | undefined;

function missionClaimDisabled(missionId: string): string {
    return pendingMissionClaims.has(missionId) || Boolean(menuUi.state?.store_busy)
        ? " disabled aria-disabled='true'"
        : "";
}

export function setMissionClaimHandler(handler: MissionClaimHandler | null): void {
    missionClaimHandler = handler;
}

export function reconcileMissionClaimResult(state: MenuState | null): void {
    const accountId = state?.account_id || null;
    if (missionClaimAccountId !== accountId) {
        missionClaimAccountId = accountId;
        pendingMissionClaims.clear();
        lastMissionClaimResultId = state?.mission_claim_result?.id || 0;
        return;
    }
    const result = state?.mission_claim_result;
    if (!result || result.id <= lastMissionClaimResultId) return;
    lastMissionClaimResultId = result.id;
    pendingMissionClaims.delete(result.mission_id);
    if (!result.success) return;
    const mission = resolveActiveMissions(state).find((item) => item.id === result.mission_id);
    if (mission && mission.claimed && missionClaimHandler) {
        missionClaimHandler(mission, result.doubled_by_ad);
    }
}

export function claimMission(missionId: string, doubleWithAd: boolean): void {
    if (!missionId) return;
    if (pendingMissionClaims.has(missionId)) return;

    const sendClaim = (doubled: boolean) => {
        pendingMissionClaims.add(missionId);
        send("claim_mission_reward", { mission_id: missionId, doubled_by_ad: doubled });
    };

    if (doubleWithAd && isRewardedAdAvailable()) {
        window.SOW_portalRewardedBreak!().then(function (watched: boolean) {
            if (watched) {
                sendClaim(true);
            }
        });
        return;
    }

    sendClaim(false);
}

function trackMissionSwap(mission: MenuMission | undefined, adFunded: boolean): void {
    if (typeof window.SOW_trackExperienceEvent !== "function") return;
    window.SOW_trackExperienceEvent({
        name: "mission_swap",
        props: {
            mission_id: mission?.id || "",
            tier: mission?.category || "",
            used_ad: adFunded,
        },
    });
}

function performSwapMission(missionId: string, adFunded: boolean): void {
    if (!missionId) return;
    const missions = resolveActiveMissions(menuUi.state);
    const mission = missions.find((m) => m.id === missionId);
    if (adFunded && isRewardedAdAvailable()) {
        window.SOW_portalRewardedBreak!().then(function (watched: boolean) {
            if (watched) {
                trackMissionSwap(mission, true);
                send("swap_mission", { mission_id: missionId, ad_funded: true });
            }
        });
        return;
    }
    trackMissionSwap(mission, false);
    send("swap_mission", { mission_id: missionId, ad_funded: false });
}

export function requestSwapMission(missionId: string, adFunded: boolean): void {
    if (!missionId) return;
    const missions = resolveActiveMissions(menuUi.state);
    const mission = missions.find((m) => m.id === missionId);
    if (!mission || !mission.swappable || mission.completed || mission.claimed || mission.locked) return;
    if (mission.progress > 0) {
        menuUi.swapConfirmMissionId = missionId;
        menuUi.swapConfirmAd = adFunded;
        render();
        return;
    }
    menuUi.swapConfirmMissionId = null;
    performSwapMission(missionId, adFunded);
}

export function confirmSwapMission(missionId: string, adFunded: boolean): void {
    menuUi.swapConfirmMissionId = null;
    menuUi.swapConfirmAd = false;
    performSwapMission(missionId, adFunded);
    render();
}

export function cancelSwapMission(): void {
    if (!menuUi.swapConfirmMissionId) return;
    menuUi.swapConfirmMissionId = null;
    menuUi.swapConfirmAd = false;
    render();
}
