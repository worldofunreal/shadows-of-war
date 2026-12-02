export function resetDropdownPosition(menu: HTMLElement) {
    menu.style.position = "";
    menu.style.insetInlineEnd = "";
    menu.style.left = "";
    menu.style.right = "";
    menu.style.top = "";
    menu.style.width = "";
    menu.style.minWidth = "";
    menu.style.maxHeight = "";
    delete menu.dataset.placement;
}

const dropdownTimers = new WeakMap<HTMLElement, { open?: number; close?: number }>();

function dropdownMotionReduced(): boolean {
    if (typeof document !== "undefined") {
        if (document.hidden) return true;
        if (document.getElementById("sow-menu")?.dataset.reducedMotion === "true") return true;
    }
    return (
        typeof window !== "undefined" &&
        typeof window.matchMedia === "function" &&
        window.matchMedia("(prefers-reduced-motion: reduce)").matches
    );
}

function clearDropdownTimer(menu: HTMLElement, kind: "open" | "close") {
    const entry = dropdownTimers.get(menu);
    if (!entry) return;
    const id = entry[kind];
    if (id !== undefined) {
        window.clearTimeout(id);
        delete entry[kind];
    }
}

function positionDropdown(trigger: Element, menu: HTMLElement) {
    const rect = trigger.getBoundingClientRect();
    const viewportWidth = document.documentElement.clientWidth || window.innerWidth;
    const viewportHeight = document.documentElement.clientHeight || window.innerHeight;
    const edge = 8;
    const gap = 6;
    const maxHeight = Math.min(240, Math.max(40, viewportHeight - edge * 2));
    const minWidth = parseFloat(getComputedStyle(menu).getPropertyValue("--sow-dropdown-min-width")) || 0;
    const width = Math.max(0, Math.min(viewportWidth - edge * 2, Math.max(rect.width, minWidth)));
    const rtl = document.documentElement.dir === "rtl";
    let left = rtl ? rect.right - width : rect.left;
    left = Math.max(edge, Math.min(left, viewportWidth - width - edge));

    menu.style.position = "fixed";
    menu.style.insetInlineEnd = "auto";
    menu.style.left = left + "px";
    menu.style.right = "auto";
    menu.style.width = width + "px";
    menu.style.minWidth = width + "px";

    const desiredHeight = Math.min(menu.scrollHeight, maxHeight);
    const below = viewportHeight - rect.bottom - gap - edge;
    const above = rect.top - gap - edge;
    const opensBelow = below >= desiredHeight || below >= above;
    menu.dataset.placement = opensBelow ? "bottom" : "top";
    const available = opensBelow ? below : above;
    const menuMaxHeight = Math.max(40, Math.min(maxHeight, available));
    menu.style.maxHeight = menuMaxHeight + "px";

    const height = Math.min(menu.scrollHeight, menuMaxHeight);
    const top = opensBelow ? rect.bottom + gap : rect.top - gap - height;
    menu.style.top = Math.max(edge, Math.min(top, viewportHeight - height - edge)) + "px";
}

export function syncDropdownScope(
    scope: ParentNode,
    openKey: string | null,
    focusTarget?: HTMLElement | null,
) {
    const reduced = dropdownMotionReduced();
    const dropdowns = scope.querySelectorAll<HTMLElement>("[data-control-dropdown]");
    for (let i = 0; i < dropdowns.length; i++) {
        const dropdown = dropdowns[i];
        const key = dropdown.dataset.dropdownKey;
        const open = openKey === key;
        const trigger = dropdown.querySelector<HTMLElement>("[data-role='dropdown-trigger']");
        const menu = dropdown.querySelector<HTMLElement>("[role='listbox']");
        if (!trigger || !menu) continue;
        trigger.setAttribute("aria-expanded", String(open));
        if (open) {
            const wasActive = menu.classList.contains("is-dropdown-open") && !menu.classList.contains("is-closing");
            clearDropdownTimer(menu, "close");
            menu.classList.remove("is-closing");
            menu.classList.add("is-dropdown-open");
            menu.hidden = false;
            positionDropdown(trigger, menu);
            if (!wasActive && !reduced) {
                clearDropdownTimer(menu, "open");
                menu.classList.add("is-opening");
                const entry = dropdownTimers.get(menu) || {};
                entry.open = window.setTimeout(() => {
                    clearDropdownTimer(menu, "open");
                    menu.classList.remove("is-opening");
                }, 170);
                dropdownTimers.set(menu, entry);
            }
        } else {
            const wasOpen = menu.classList.contains("is-dropdown-open") || !menu.hidden;
            menu.classList.remove("is-dropdown-open");
            if (wasOpen && !reduced) {
                if (!menu.classList.contains("is-closing")) {
                    clearDropdownTimer(menu, "open");
                    menu.classList.remove("is-opening");
                    menu.hidden = false;
                    menu.classList.add("is-closing");
                    const finishClose = () => {
                        clearDropdownTimer(menu, "close");
                        if (!menu.classList.contains("is-closing")) return;
                        menu.classList.remove("is-closing");
                        menu.hidden = true;
                        resetDropdownPosition(menu);
                    };
                    menu.addEventListener(
                        "animationend",
                        (event) => {
                            if (event.target === menu && event.animationName.startsWith("sow-dropdown-out")) {
                                finishClose();
                            }
                        },
                        { once: true },
                    );
                    const entry = dropdownTimers.get(menu) || {};
                    entry.close = window.setTimeout(finishClose, 130);
                    dropdownTimers.set(menu, entry);
                }
            } else {
                clearDropdownTimer(menu, "open");
                clearDropdownTimer(menu, "close");
                menu.classList.remove("is-opening", "is-closing");
                menu.hidden = true;
                resetDropdownPosition(menu);
            }
        }
        const input = dropdown.querySelector<HTMLInputElement>("[data-dropdown-value]");
        const value = input ? input.value : "";
        const label = dropdown.querySelector<HTMLElement>("[data-dropdown-label]");
        const options = dropdown.querySelectorAll<HTMLElement>("[role='option']");
        for (let j = 0; j < options.length; j++) {
            const selected = options[j].dataset.dropdownOptionValue === value;
            options[j].setAttribute("aria-selected", String(selected));
            if (label && selected) {
                const shortLabel = options[j].dataset.dropdownOptionShort;
                label.textContent = shortLabel || options[j].textContent;
            }
        }
    }
    if (focusTarget) focusTarget.focus();
}

(function () {
    "use strict";

    function escapeHtml(value: unknown) {
        return String(value == null ? "" : value)
            .replace(/&/g, "&amp;")
            .replace(/</g, "&lt;")
            .replace(/>/g, "&gt;")
            .replace(/"/g, "&quot;")
            .replace(/'/g, "&#39;");
    }

    window.SOW_renderDropdown = function (config: Parameters<typeof SOW_renderDropdown>[0]) {
        const value = config.value == null ? "" : String(config.value);
        const options = config.options || [];
        const key = String(config.key);
        const inputAttrs =
            " data-dropdown-value" +
            (config.setting ? " data-setting='" + escapeHtml(config.setting) + "'" : "");
        const selected = options.find(function (option) {
            return String(option.value) === value;
        });
        const displayLabel = selected ? (selected.shortLabel || selected.label) : value;
        const iconHtml = config.icon
            ? "<span class='sow-control-dropdown__icon' aria-hidden='true'>" + config.icon + "</span>"
            : "";
        return (
            "<div class='sow-control-dropdown" +
            (config.className ? " " + escapeHtml(config.className) : "") +
            "' data-control-dropdown data-dropdown-key='" +
            escapeHtml(key) +
            "'>" +
            "<button class='sow-control-dropdown__trigger' type='button' data-command='toggle_dropdown' data-dropdown-key='" +
            escapeHtml(key) +
            "' data-role='dropdown-trigger' aria-label='" +
            escapeHtml(config.label || "") +
            "' aria-haspopup='listbox' aria-expanded='false' aria-controls='sow-dropdown-" +
            escapeHtml(key) +
            "'>" +
            "<span class='sow-control-dropdown__trigger-content'>" +
            iconHtml +
            "<span data-dropdown-label>" +
            escapeHtml(displayLabel) +
            "</span>" +
            "</span><span class='sow-control-dropdown__chevron' aria-hidden='true'>⌄</span>" +
            "</button>" +
            "<div class='sow-control-dropdown__menu' id='sow-dropdown-" +
            escapeHtml(key) +
            "' role='listbox' aria-label='" +
            escapeHtml(config.label || "") +
            "' hidden>" +
            options
                .map(function (option) {
                    const isSelected = String(option.value) === value;
                    const shortAttr = option.shortLabel
                        ? " data-dropdown-option-short='" + escapeHtml(option.shortLabel) + "'"
                        : "";
                    return (
                        "<button class='sow-control-dropdown__option' type='button' role='option' data-command='select_dropdown' data-dropdown-key='" +
                        escapeHtml(key) +
                        "' data-dropdown-option-value='" +
                        escapeHtml(option.value) +
                        "'" +
                        shortAttr +
                        " aria-selected='" +
                        (isSelected ? "true" : "false") +
                        "'>" +
                        escapeHtml(option.label) +
                        "</button>"
                    );
                })
                .join("") +
            "</div>" +
            "<input type='hidden' name='" +
            escapeHtml(config.name || key) +
            "' value='" +
            escapeHtml(value) +
            "' data-dropdown-input" +
            inputAttrs +
            ">" +
            "</div>"
        );
    };
})();
