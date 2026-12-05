// Owns the handoff between server settlement, reward presentation and menu guides.
// Guide definitions cannot release this gate.

import type { MenuState } from "./main_menu.state.ts";

interface FlowPresentation {
    visible?: boolean;
    ready?: boolean;
    running?: boolean;
    receipts?: unknown[];
    screen?: string;
}

// Store purchases have a "purchase:" receipt and no match, so a settling exit does not hold them.
function isStorePurchaseReceipt(receipt: unknown): boolean {
    const id = (receipt as { id?: unknown } | null)?.id;
    return typeof id === "string" && id.indexOf("purchase:") === 0;
}

function create() {
    let phase = "waiting";
    let key: string | null = null;
    let requestedScreen: string | null = null;
    let destinationDelivered = false;
    let destinationHeld = false;
    let exitConfirmed = true;

    function update(state: MenuState | null, presentation?: FlowPresentation) {
        presentation = presentation || {};
        const context = state && state.menu_return;
        const nextKey =
            state &&
            [
                state.account_id || "",
                context && context.cycle_id,
                context && context.source,
                context && context.match_id,
            ].join(":");
        if (key !== nextKey) {
            key = nextKey;
            requestedScreen = (context && context.requested_screen) || null;
            destinationDelivered = false;
            destinationHeld = false;
        }
        if (!destinationDelivered && context && context.requested_screen)
            requestedScreen = context.requested_screen;
        let confirmed = context
            ? context.account_id === state.account_id &&
              context.cycle_id === state.loader_cycle_id &&
              (context.status === "confirmed" || context.status === "not_applicable")
            : state && state.profile_ready === true;
        if (confirmed && context && context.status === "confirmed") {
            const expected = context.receipt_ids || [];
            confirmed =
                expected.length > 0 &&
                expected.every(function (id) {
                    return (state.reward_receipts || []).some(function (receipt) {
                        return (
                            receipt.id === id &&
                            receipt.match_id === context.match_id &&
                            (receipt.status === "applied" || receipt.status === "presented")
                        );
                    });
                });
        }
        exitConfirmed = confirmed === true;
        if (!state || state.phase !== "MainMenu" || !presentation.visible || !presentation.ready) {
            phase = "waiting";
        } else if (!confirmed) {
            // Exit still settling: only store purchases, which carry no match, may present.
            const purchased = (presentation.receipts || []).some(isStorePurchaseReceipt);
            phase = context && purchased ? "rewards" : "waiting";
        } else if (presentation.running || (presentation.receipts || []).length) {
            phase = "rewards";
        } else if (context && context.ranked_result && !context.ranked_result_presented) {
            phase = "ranked";
        } else if (requestedScreen && !destinationDelivered) {
            phase = "destination";
        } else {
            if (destinationHeld && presentation.screen === "home") destinationHeld = false;
            phase = destinationHeld ? "destination" : "guide";
        }
        return phase;
    }

    return {
        update: update,
        canGuide: function () {
            return phase === "guide";
        },
        canPresent: function () {
            return phase === "rewards";
        },
        presentable: function <T>(receipts: T[]): T[] {
            return exitConfirmed ? receipts : receipts.filter(isStorePurchaseReceipt);
        },
        canPresentRanked: function () {
            return phase === "ranked";
        },
        takeDestination: function () {
            if (phase !== "destination" || destinationDelivered) return null;
            destinationDelivered = true;
            destinationHeld = true;
            return requestedScreen;
        },
        phase: function () {
            return phase;
        },
    };
}

const api = { create: create };

export default api;
