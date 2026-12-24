/**
 * Web boot loader — splash + progress bar until Rust publishes loader_done.
 */
(function () {
    "use strict";

    type LeaderArt = {
        url: string;
        image: HTMLImageElement;
        ready: boolean;
        promise: Promise<boolean>;
    };
    type LoaderState = {
        ranked_matchup_html?: string;
        settings?: { reduced_motion?: boolean };
        loader_job?: string;
        loader_leader?: unknown;
        loader_cycle_id?: unknown;
        loader_done?: boolean;
        intro_draft_prewarm?: boolean;
        loader_progress?: unknown;
        map_download_error?: boolean;
        leaders?: { id?: unknown; slug?: unknown; art_slug?: unknown }[];
    };

    const ENTER_MS = 200;
    const FADEOUT_MS = 250;
    const BAR_ASPECT = 2064 / 512;
    const MOBILE_BAR_SCALE = 1.35;
    const MOBILE_BREAKPOINT = 600;
    const LEADER_ART_MEDIA = "(orientation: portrait)";

    const LAYOUT = {
        portrait: {
            barWidthRatio: 0.76,
            barSidePadPx: 32,
            bottomRatio: 0.06,
            bottomMinPx: 24,
            textSizePx: 11,
            textNudgePx: -1,
        },
        landscape: {
            barMaxWidth: 480,
            barWidthRatio: 0.42,
            bottomRatio: 0.07,
            bottomMinPx: 32,
            textSizePx: 13,
            textNudgePx: -2,
        },
    };

    function assetPathVariants(file: string, folder?: string) {
        folder = folder || "loader";
        const bootBase = window.SOW_BOOT_UI_BASE;
        if (bootBase && typeof bootBase === "string") {
            const root = bootBase.replace(/\/$/, "");
            if (folder === "loader") return [root + "/" + file];
            return [root.replace(/\/loader$/, "") + "/" + folder + "/" + file];
        }
        const base = window.SOW_ASSETS_URL;
        if (base && typeof base === "string") {
            const root = base.replace(/\/$/, "");
            return [root + "/shell/" + folder + "/" + file];
        }
        // Strict endpoints: a missing SOW_ASSETS_URL is a packaging bug —
        // fail loudly instead of guessing a CDN URL (guessing once loaded
        // the wrong origin).
        throw new Error("SOW_ASSETS_URL is not set; cannot resolve boot UI asset: " + file);
    }

    function wireAssetFallback(img: HTMLImageElement, file: string, requireCors = true) {
        const variants = assetPathVariants(file);
        let attempt = 0;
        img.onerror = function () {
            attempt += 1;
            if (attempt < variants.length) {
                setImgSrc(img, assetUrl(variants[attempt]), requireCors);
            }
        };
    }

    function assetUrl(path: string) {
        const versions: Record<string, string | undefined> = window.SOW_ASSET_TS || {};
        let keyed: string | undefined;
        for (const root of ["/assets/", "/"]) {
            const at = path.indexOf(root);
            if (at >= 0) {
                keyed = versions[path.slice(at)];
                if (keyed !== undefined) break;
            }
        }
        if (keyed === undefined) keyed = window.SOW_BUILD_TS;
        if (keyed && keyed !== "__BUILD_TS__") {
            return path + "?v=" + encodeURIComponent(keyed);
        }
        return path;
    }

    function leaderArtUrl(slug: string, variant?: string) {
        if (!/^[a-z0-9_]+$/.test(String(slug || ""))) return "";
        variant = variant || leaderArtVariant();
        if (variant !== "desktop" && variant !== "mobile") return "";
        return assetUrl(assetPathVariants(encodeURIComponent(slug) + "_" + variant + ".webp", "leaders")[0]);
    }

    function leaderArtVariant() {
        return window.matchMedia
            ? window.matchMedia(LEADER_ART_MEDIA).matches
                ? "mobile"
                : "desktop"
            : window.innerHeight >= window.innerWidth
              ? "mobile"
              : "desktop";
    }

    function prepareLeaderArt(slug: string, fetchPriority?: string, menuBackdrop = false) {
        slug = String(slug || "");
        if (!/^[a-z0-9_]+$/.test(slug)) return Promise.resolve(false);

        const url = leaderArtUrl(slug);
        let art = preparingMenuBackdrop?.url === url
            ? preparingMenuBackdrop
            : preparedLeaderArt?.url === url
              ? preparedLeaderArt
              : readyMenuBackdrop?.url === url
                ? readyMenuBackdrop
                : null;
        if (!art) {
            const warmed = warmLeaderImages.get(url);
            const image = warmed ?? new Image();
            image.decoding = "async";
            image.fetchPriority = fetchPriority === "low" ? "low" : "high";
            const promise = new Promise<boolean>((resolve) => {
                image.onload = () => resolve(true);
                image.onerror = () => resolve(false);
                if (warmed?.complete) resolve(warmed.naturalWidth > 0);
            }).then(async (loaded) => {
                if (!loaded) return false;
                try {
                    await image.decode?.();
                    return true;
                } catch {
                    return false;
                }
            });
            const prepared: LeaderArt = { url, image, ready: false, promise };
            preparedLeaderArt = prepared;
            art = prepared;
            void promise.then((ready) => {
                prepared.ready = ready;
                image.onload = null;
                image.onerror = null;
                if (ready) return;
                warmLeaderImages.delete(url);
                if (preparedLeaderArt === prepared) preparedLeaderArt = null;
            });
            if (!warmed) image.src = url;
        }

        if (menuBackdrop && preparingMenuBackdrop !== art) {
            const selected = art;
            preparingMenuBackdrop = selected;
            void selected.promise.then((ready) => {
                if (ready && preparingMenuBackdrop === selected) readyMenuBackdrop = selected;
            });
        }
        return art.promise;
    }

    /** Downloads loader art without decoding it, so a set of candidates costs bytes, not bitmaps. */
    function warmLeaderArt(slugs: string[]) {
        const urls = new Set(slugs.map((slug) => leaderArtUrl(slug)).filter(Boolean));
        for (const url of warmLeaderImages.keys()) if (!urls.has(url)) warmLeaderImages.delete(url);
        for (const url of urls) {
            if (warmLeaderImages.has(url)) continue;
            const image = new Image();
            image.fetchPriority = "low";
            image.onerror = () => warmLeaderImages.delete(url);
            image.src = url;
            warmLeaderImages.set(url, image);
        }
    }

    function localizedLoaderText() {
        if (typeof window.SOW_t === "function") {
            const value = window.SOW_t("menu.loading");
            if (value && value !== "[menu.loading]") return value;
        }
        return "Loading...";
    }

    function refreshLoaderText() {
        if (loaderText) loaderText.textContent = localizedLoaderText();
    }

    function setLoaderMapError(state: LoaderState | null | undefined) {
        const box = document.getElementById("loader-map-error");
        const message = document.getElementById("loader-map-error-text");
        const retry = document.getElementById("loader-map-retry");
        if (!box || !message || !retry) return;
        const failed = !!(state && state.map_download_error === true);
        box.hidden = !failed;
        if (failed) {
            message.textContent =
                typeof window.SOW_t === "function"
                    ? window.SOW_t("lobbies.map_download_failed")
                    : "Map download failed.";
            retry.textContent =
                typeof window.SOW_t === "function"
                    ? window.SOW_t("lobbies.map_download_retry")
                    : "RETRY DOWNLOAD";
        }
    }

    function isCrossOriginAssetUrl(url: string) {
        try {
            const resolved = new URL(url, window.location.href);
            return resolved.origin !== window.location.origin;
        } catch {
            return false;
        }
    }

    /** Set src after crossOrigin so CDN boot art can be read in canvas (portal iframe). */
    function setImgSrc(img: HTMLImageElement | null, url: string, requireCors = true) {
        if (!img || !url) {
            return;
        }
        const crossOrigin = requireCors && isCrossOriginAssetUrl(url);
        if (
            img.src === new URL(url, window.location.href).href &&
            (crossOrigin ? img.crossOrigin === "anonymous" : !img.crossOrigin)
        ) {
            return;
        }
        if (crossOrigin) {
            img.crossOrigin = "anonymous";
        } else {
            img.removeAttribute("crossorigin");
        }
        img.src = url;
    }

    function applySplashArt(image: HTMLImageElement) {
        const source = root?.querySelector<HTMLSourceElement>(".splash-picture source");
        if (source) source.srcset = assetUrl(assetPathVariants("sow-splash-mobile.webp")[0]);
        const file = "sow-splash-desktop.webp";
        wireAssetFallback(image, file);
        setImgSrc(image, assetUrl(assetPathVariants(file)[0]));
    }

    function stateLeader(state: LoaderState | null | undefined) {
        const selected = String((state && state.loader_leader) || "");
        if (selected === "random") return null;
        const leaders = state && Array.isArray(state.leaders) ? state.leaders : [];
        return leaders.find(
            (entry) =>
                String((entry && entry.id) || "") === selected ||
                String((entry && entry.slug) || "") === selected,
        );
    }

    function leaderSlugForState(state: LoaderState | null | undefined) {
        const selected = String((state && state.loader_leader) || "");
        if (selected === "random") return "random";
        const leader = stateLeader(state);
        const slug =
            leader && typeof leader.art_slug === "string"
                ? leader.art_slug
                : leader && typeof leader.slug === "string"
                  ? leader.slug
                  : "";
        return /^[a-z0-9_]+$/.test(slug) ? slug : null;
    }

    function loaderCycleId(state: LoaderState | null | undefined) {
        const value = state && state.loader_cycle_id;
        return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : null;
    }

    function mountLoaderArt(art: LeaderArt | null) {
        const image = art?.image;
        const previous = root?.querySelector(".splash-picture");
        if (image && previous?.contains(image)) return;
        previous?.remove();
        if (!root || !image) return;

        const frame = document.createElement("div");
        frame.className = "splash-picture";
        image.className = "splash-bg";
        image.alt = "";
        frame.appendChild(image);
        root.prepend(frame);
    }

    function syncLoaderArt(state: LoaderState) {
        // The hero pick already chose this match's art.
        if (heroLoader) {
            matchArtCycleId = activeLoaderCycleId;
            return;
        }
        if (
            !root ||
            !loaderReadyDispatched ||
            matchArtCycleId === activeLoaderCycleId ||
            (state.loader_job !== "EnterGame" && state.loader_job !== "ExitGame")
        ) {
            return;
        }

        matchArtCycleId = activeLoaderCycleId;
        if (state.loader_job === "EnterGame" || !activeMatchArt) {
            const slug = leaderSlugForState(state);
            const readyPreview =
                slug && preparedLeaderArt?.ready && preparedLeaderArt.url === leaderArtUrl(slug)
                    ? preparedLeaderArt
                    : null;
            activeMatchArt = readyMenuBackdrop ?? readyPreview;
        }

        // A match may only display art the menu has already decoded. Keep that
        // exact image through exit. Adding srcset here could start a new request.
        mountLoaderArt(activeMatchArt);
    }

    let root: HTMLElement | null = null;
    let barFill: HTMLElement | null = null;
    let barFull: HTMLElement | null = null;
    let loaderText: HTMLElement | null = null;
    let finishing = false;
    let finishTimer = 0;
    let hideTimer = 0;
    let reportedProgress: number | null = null;
    let initialized = false;
    let listenersBound = false;
    let mapRetryListenerBound = false;
    let loaderVisible = false;
    let loaderReadyDispatched = false;
    let preparedLeaderArt: LeaderArt | null = null;
    let preparingMenuBackdrop: LeaderArt | null = null;
    let readyMenuBackdrop: LeaderArt | null = null;
    let activeMatchArt: LeaderArt | null = null;
    let matchArtCycleId = -1;
    let activeLoaderCycleId = -1;
    let completedLoaderCycleId = -1;
    let finishingLoaderCycleId = -1;
    let latestLoaderState: LoaderState | null = null;
    const warmLeaderImages = new Map<string, HTMLImageElement>();
    /** Set from the hero pick until its match loader finishes. */
    let heroLoader: { wasVisible: boolean } | null = null;

    function isMobile() {
        return window.innerWidth < MOBILE_BREAKPOINT;
    }

    function layoutMode() {
        if (isMobile() && window.innerWidth <= window.innerHeight) {
            return "portrait";
        }
        return "landscape";
    }

    function layoutConfig(mode: "portrait" | "landscape") {
        return LAYOUT[mode];
    }

    function barWidthFor(mode: "portrait" | "landscape", screenW: number, scale: number) {
        if (mode === "portrait") {
            const inner = Math.max(160, screenW - LAYOUT.portrait.barSidePadPx * 2);
            return Math.min(inner * LAYOUT.portrait.barWidthRatio * scale, screenW * 0.92, 560);
        }
        return Math.min(
            Math.min(LAYOUT.landscape.barMaxWidth, screenW * LAYOUT.landscape.barWidthRatio) * scale,
            screenW * 0.84,
        );
    }

    function stageSize() {
        const vv = window.visualViewport;
        if (vv && vv.width > 0 && vv.height > 0) {
            return {
                w: vv.width,
                h: vv.height,
                top: vv.offsetTop,
                left: vv.offsetLeft,
            };
        }
        return {
            w: window.innerWidth,
            h: window.innerHeight,
            top: 0,
            left: 0,
        };
    }

    function layout() {
        if (!root || !loaderVisible) return;
        const mode = layoutMode();
        const cfg = layoutConfig(mode);
        const { w: screenW, h: screenH, top, left } = stageSize();
        const scale = isMobile() ? MOBILE_BAR_SCALE : 1;

        root.style.top = top + "px";
        root.style.left = left + "px";
        root.style.width = screenW + "px";
        root.style.height = screenH + "px";
        const barWidth = barWidthFor(mode, screenW, scale);
        const barHeight = barWidth / BAR_ASPECT;
        const bottomPadding = Math.max(screenH * cfg.bottomRatio, cfg.bottomMinPx);

        root.dataset.layout = mode;

        const barWrapEl = document.getElementById("loader-bar-wrap");
        if (barWrapEl) {
            barWrapEl.style.width = barWidth + "px";
            barWrapEl.style.height = barHeight + "px";
        }
        const footerEl = document.getElementById("loader-footer");
        if (footerEl) footerEl.style.bottom = "max(" + bottomPadding + "px, var(--sow-sab))";
        if (loaderText) {
            loaderText.style.fontSize = cfg.textSizePx + "px";
            loaderText.style.marginTop = cfg.textNudgePx + "px";
        }
    }

    /**
     * Two opposite slides reveal the full bar. They run on the compositor, so the bar keeps moving
     * while map parsing holds the main thread.
     */
    function setBar(progress: number, durationMs: number) {
        if (!barFill || !barFull) return;
        const hidden = (1 - Math.max(0, Math.min(1, progress))) * 100;
        const transition = durationMs > 0 ? "transform " + durationMs + "ms ease-out" : "none";
        barFill.style.transition = barFull.style.transition = transition;
        barFill.style.transform = "translate3d(" + -hidden + "%, 0, 0)";
        barFull.style.transform = "translate3d(" + hidden + "%, 0, 0)";
    }

    /** Slow creep toward 88% until Rust reports; Rust owns completion. */
    function startProgress() {
        reportedProgress = null;
        setBar(0, 0);
        void barFill?.offsetWidth;
        setBar(0.88, 2500);
    }

    function reportProgress(state: LoaderState) {
        const progress = Number(state.loader_progress);
        if (!Number.isFinite(progress)) return;
        // Keep the single visible loader moving forward across Boot -> EnterGame.
        const next = Math.max(reportedProgress ?? 0, Math.min(1, progress));
        if (next === reportedProgress) return;
        reportedProgress = next;
        setBar(next, 400);
    }

    function isReducedMotion() {
        return Boolean(
            root?.dataset.reducedMotion === "true" ||
                window.matchMedia?.("(prefers-reduced-motion: reduce)").matches,
        );
    }

    function cancelFinishTimers() {
        if (finishTimer) {
            clearTimeout(finishTimer);
            finishTimer = 0;
        }
        if (hideTimer) {
            clearTimeout(hideTimer);
            hideTimer = 0;
        }
    }

    function buildDom() {
        root = document.getElementById("web-loader");
        if (!root) {
            root = document.createElement("div");
            root.id = "web-loader";
            root.setAttribute("aria-live", "polite");
            root.setAttribute("aria-busy", "true");
            root.innerHTML = `
                <picture class="splash-picture">
                    <source id="splash-mobile" media="(max-width: 599px)">
                    <img id="splash-bg" class="splash-bg" alt="" decoding="async" fetchpriority="high">
                </picture>
                <div id="loader-footer" class="loader-footer">
                    <section id="loader-map-error" class="loader-map-error" hidden aria-live="assertive">
                        <span id="loader-map-error-text"></span>
                        <button id="loader-map-retry" type="button"></button>
                    </section>
                    <div id="loader-bar-wrap" class="loader-bar-wrap">
                        <img id="loader-bar-empty" class="loader-bar-empty" alt="" decoding="async" fetchpriority="high">
                        <div id="loader-bar-fill" class="loader-bar-fill">
                            <img id="loader-bar-full" class="loader-bar-full" alt="" decoding="async" fetchpriority="low">
                        </div>
                        <p id="loader-text" class="loader-text">Loading...</p>
                    </div>
                </div>
            `;
            document.body.appendChild(root);
        }

        barFill = document.getElementById("loader-bar-fill");
        barFull = document.getElementById("loader-bar-full");
        loaderText = document.getElementById("loader-text");
        const retryButton = document.getElementById("loader-map-retry");
        if (retryButton && !mapRetryListenerBound && typeof retryButton.addEventListener === "function") {
            retryButton.addEventListener("click", () => {
                if (typeof window.SOW_menu_command === "function") {
                    window.SOW_menu_command(JSON.stringify({ type: "retry_map_download" }));
                }
            });
            mapRetryListenerBound = true;
        }

        if (!initialized) {
            const splashImage = root.querySelector<HTMLImageElement>(".splash-bg");
            if (splashImage && !splashImage.getAttribute("src")) applySplashArt(splashImage);
            // These bar sprites are DOM-only, so preserve the no-CORS preload request.
            setImgSrc(
                document.getElementById("loader-bar-empty") as HTMLImageElement,
                assetUrl(assetPathVariants("loader_empty.webp")[0]),
                false,
            );
            setImgSrc(
                document.getElementById("loader-bar-full") as HTMLImageElement,
                assetUrl(assetPathVariants("loader_full.webp")[0]),
                false,
            );
            wireAssetFallback(
                document.getElementById("loader-bar-empty") as HTMLImageElement,
                "loader_empty.webp",
                false,
            );
            wireAssetFallback(
                document.getElementById("loader-bar-full") as HTMLImageElement,
                "loader_full.webp",
                false,
            );
        }

        layout();
        if (!listenersBound) {
            window.addEventListener("resize", layout);
            window.addEventListener("orientationchange", layout);
            if (window.visualViewport) {
                window.visualViewport.addEventListener("resize", layout);
                window.visualViewport.addEventListener("scroll", layout);
            }
            listenersBound = true;
        }
        if (!initialized) {
            initialized = true;
            loaderVisible = true;
            root.style.visibility = "visible";
            root.style.opacity = "1";
            root.style.pointerEvents = "auto";
            root.setAttribute("aria-hidden", "false");
            layout();
            startProgress();
        }
    }

    function completeLoaderCycle(cycleId: number) {
        completedLoaderCycleId = cycleId;
        if (!loaderReadyDispatched) {
            loaderReadyDispatched = true;
            window.SOW_INITIAL_LOADER_READY = true;
            window.dispatchEvent(new Event("sow:loader-ready"));
        }
        window.dispatchEvent(
            new CustomEvent("sow:loader-cycle-ready", { detail: { cycle_id: cycleId } }),
        );
    }

    function finish(cycleId: number) {
        if (!root || !loaderVisible || cycleId !== activeLoaderCycleId || cycleId <= completedLoaderCycleId)
            return;
        if (finishing) return;
        const closingRoot = root;
        root.querySelector(".sow-ranked__loader")?.remove();
        root.classList.remove("has-ranked-matchup");
        finishing = true;
        finishingLoaderCycleId = cycleId;
        cancelFinishTimers();
        if (typeof window.SOW_trackExperienceEvent === "function") {
            window.SOW_trackExperienceEvent({ name: "shell_loaded" });
        }
        heroLoader = null;
        root.style.pointerEvents = "none";
        setBar(1, isReducedMotion() ? 0 : 140);

        const settleMs = isReducedMotion() ? 0 : 140;
        finishTimer = setTimeout(() => {
            finishTimer = 0;
            if (
                !root ||
                root !== closingRoot ||
                activeLoaderCycleId !== cycleId ||
                finishingLoaderCycleId !== cycleId
            )
                return;
            root.style.pointerEvents = "none";
            root.setAttribute("aria-busy", "false");
            window.dispatchEvent(new CustomEvent("sow:boot-mark", { detail: "loader-hidden" }));
            loaderVisible = false;
            finishing = false;
            finishingLoaderCycleId = -1;
            completeLoaderCycle(cycleId);

            if (isReducedMotion()) {
                root.classList.remove("is-entering", "is-exiting");
                root.style.opacity = "0";
                root.style.visibility = "hidden";
                root.setAttribute("aria-hidden", "true");
                if (latestLoaderState?.loader_job !== "EnterGame") {
                    root.querySelector(".splash-picture")?.remove();
                    activeMatchArt = null;
                }
                return;
            }

            root.classList.remove("is-entering");
            root.style.transition = "";
            void root.offsetWidth;
            root.classList.add("is-exiting");
            hideTimer = setTimeout(() => {
                hideTimer = 0;
                if (!root || root !== closingRoot || loaderVisible) return;
                root.style.visibility = "hidden";
                root.style.opacity = "0";
                root.setAttribute("aria-hidden", "true");
                root.classList.remove("is-exiting");
                if (latestLoaderState?.loader_job !== "EnterGame") {
                    root.querySelector(".splash-picture")?.remove();
                    activeMatchArt = null;
                }
            }, FADEOUT_MS + 40);
        }, settleMs);
    }

    function syncRankedMatchup(state: LoaderState) {
        if (!root) return;
        let panel = root.querySelector<HTMLElement>(".sow-ranked__loader");
        const sameCycle = panel?.dataset.cycle === String(state.loader_cycle_id);
        // Playing publishes a smaller HUD payload while the same loader finishes.
        const markup = state.loader_job === "EnterGame"
            ? state.ranked_matchup_html ?? (sameCycle ? panel?.dataset.markup || "" : "") : "";
        root.classList.toggle("has-ranked-matchup", !!markup);
        root.dataset.reducedMotion = String(!!state.settings?.reduced_motion);
        if (!markup) { panel?.remove(); return; }
        if (!panel) {
            panel = document.createElement("section");
            panel.className = "sow-ranked__loader";
            panel.dataset.cycle = String(state.loader_cycle_id);
            root.appendChild(panel);
        }
        // Keep the same cards while progress updates; only a new encounter changes them.
        if (panel.dataset.markup !== markup) { panel.innerHTML = markup; panel.dataset.markup = markup; }
    }

    function hideBehindDraft() {
        if (!root) return;
        cancelFinishTimers();
        root.classList.remove("is-entering", "is-exiting");
        root.style.transition = "none";
        root.style.opacity = "0";
        root.style.visibility = "hidden";
        root.style.pointerEvents = "none";
        root.setAttribute("aria-hidden", "true");
        root.setAttribute("aria-busy", "false");
        loaderVisible = false;
    }

    function revealLoader(animate: boolean) {
        if (!root) return;
        cancelFinishTimers();
        finishing = false;
        root.classList.remove("is-exiting", "is-entering");
        root.style.transition = "none";
        root.style.transform = "";
        root.style.opacity = "1";
        root.style.visibility = "visible";
        root.style.pointerEvents = "auto";
        root.setAttribute("aria-hidden", "false");
        if (animate && !isReducedMotion()) {
            void root.offsetWidth;
            root.classList.add("is-entering");
        }
        loaderVisible = true;
        layout();
        startProgress();
    }

    /** Covers the hero cards with the match loader. Resolves once it is opaque. */
    function showHeroLoader(slug: string) {
        void prepareLeaderArt(slug, "high", true);
        const art = preparingMenuBackdrop;
        heroLoader = { wasVisible: loaderVisible };
        finishingLoaderCycleId = -1;
        activeMatchArt = art;
        mountLoaderArt(art?.ready ? art : null);
        if (!art?.ready)
            void art?.promise.then((ready) => {
                if (activeMatchArt !== art) return;
                if (ready) mountLoaderArt(art);
                else activeMatchArt = null;
            });
        warmLeaderImages.clear();
        revealLoader(true);
        root?.setAttribute("aria-busy", "true");
        // The match has been loading behind the cards: show what is already done.
        if (latestLoaderState?.intro_draft_prewarm === true) reportProgress(latestLoaderState);
        else setBar(0.05, 400);
        return new Promise<void>((resolve) => {
            window.setTimeout(resolve, isReducedMotion() ? 50 : ENTER_MS);
        });
    }

    /** The picked hero never reached the engine: give the screen back. */
    function releaseHeroLoader() {
        if (!heroLoader) return;
        const wasVisible = heroLoader.wasVisible;
        heroLoader = null;
        if (!wasVisible) hideBehindDraft();
    }

    function sync(state: LoaderState | null | undefined) {
        if (!state) return;
        const cycleId = loaderCycleId(state);
        if (cycleId === null || cycleId < activeLoaderCycleId || cycleId <= completedLoaderCycleId) return;
        if (cycleId > activeLoaderCycleId) {
            activeLoaderCycleId = cycleId;
            if (finishing) {
                cancelFinishTimers();
                finishing = false;
                finishingLoaderCycleId = -1;
                loaderVisible = false;
            }
        }
        if (heroLoader && (state.intro_draft_prewarm === true || state.loader_job !== "EnterGame")) {
            // The loader is up, but the engine has not received the hero yet.
            latestLoaderState = state;
            if (state.intro_draft_prewarm === true) reportProgress(state);
            return;
        }
        if (state.intro_draft_prewarm === true) {
            latestLoaderState = state;
            // A new cycle can interrupt the previous fade after loaderVisible
            // was cleared but before the element was actually hidden.
            if (root && (loaderVisible || root.getAttribute("aria-hidden") !== "true")) {
                hideBehindDraft();
                if (!loaderReadyDispatched) {
                    loaderReadyDispatched = true;
                    window.SOW_INITIAL_LOADER_READY = true;
                    window.dispatchEvent(new CustomEvent("sow:boot-mark", { detail: "loader-hidden" }));
                    window.dispatchEvent(new Event("sow:loader-ready"));
                }
            }
            return;
        }
        if (finishing && finishingLoaderCycleId === cycleId) return;
        // The final Playing payload omits the hero catalog; keep this cycle's catalog so its art still resolves.
        if (!state.leaders && latestLoaderState && latestLoaderState.leaders && loaderCycleId(latestLoaderState) === cycleId)
            state = { ...state, leaders: latestLoaderState.leaders };
        latestLoaderState = state;
        if (state.loader_done === true && state.loader_job === "Boot") {
            finish(cycleId);
            return;
        }

        if (!root) {
            finishing = false;
            buildDom();
        } else if (finishing || !loaderVisible) {
            revealLoader(loaderReadyDispatched);
        }
        syncRankedMatchup(state);
        syncLoaderArt(state);
        setLoaderMapError(state);
        reportProgress(state);
        if (loaderText) {
            loaderText.textContent = localizedLoaderText();
        }
        if (root) root.setAttribute("aria-busy", "true");
        if (state.loader_done === true) finish(cycleId);
    }

    function initWebLoader() {
        buildDom();
    }

    // Text, building and nameplate-status atlases ship as immutable cached files instead of
    // inside the engine binary: a deploy re-downloads only the code, and the browser decodes
    // them off the main thread. The engine copies the bitmaps straight to the GPU.
    const TEXT_ATLAS_PATHS = {
        // v3 uses a never-probed public path so a pre-publish 404 cannot poison
        // the long-lived immutable cache entry.
        text: "/gameplay/text/msdf-atlas-v3.webp",
        buildings: "/gameplay/buildings/atlas.webp",
        badges: "/gameplay/icons/nameplate_status_atlas.webp",
    };
    const TEXT_ATLAS_RETRY_MS = 2000;
    let textAtlasPromise: Promise<void> | null = null;
    let textAtlasFailedAt = 0;
    type TextAtlasKey = keyof typeof TEXT_ATLAS_PATHS;
    const textAtlasPromises: Partial<Record<TextAtlasKey, Promise<ImageBitmap>>> = {};

    function textAtlasUrl(path: string) {
        const base = String(window.SOW_ASSETS_URL || "").replace(/\/$/, "");
        const versions = window.SOW_ASSET_TS || {};
        let version = String(versions["/assets" + path] || window.SOW_BUILD_TS || "");
        if (version === "__BUILD_TS__") version = "";
        return base + path + (version ? "?v=" + encodeURIComponent(version) : "");
    }

    function loadTextAtlas(path: string) {
        return fetch(textAtlasUrl(path))
            .then(function (response) {
                if (!response.ok) throw new Error(path + " returned " + response.status);
                return response.blob();
            })
            .then(function (blob) {
                // Raw texels: the font atlas holds distances, not colors.
                return createImageBitmap(blob, { premultiplyAlpha: "none", colorSpaceConversion: "none" });
            });
    }

    function loadTextAtlasOnce(key: TextAtlasKey) {
        const existing = textAtlasPromises[key];
        if (existing) return existing;
        const request = loadTextAtlas(TEXT_ATLAS_PATHS[key]).catch(function (error) {
            delete textAtlasPromises[key];
            throw error;
        });
        textAtlasPromises[key] = request;
        return request;
    }

    function loadTextAtlases() {
        if (window.SOW_TEXT_ATLASES) return Promise.resolve();
        if (textAtlasPromise) return textAtlasPromise;
        if (Date.now() - textAtlasFailedAt < TEXT_ATLAS_RETRY_MS) return Promise.resolve();
        textAtlasPromise = Promise.all([
            loadTextAtlasOnce("text"),
            loadTextAtlasOnce("buildings"),
            loadTextAtlasOnce("badges"),
        ])
            .then(function (bitmaps) {
                window.SOW_TEXT_ATLASES = { text: bitmaps[0], buildings: bitmaps[1], badges: bitmaps[2] };
            })
            .catch(function (error) {
                console.error("[SOW] text atlases could not be loaded:", error);
                textAtlasFailedAt = Date.now();
            })
            .finally(function () {
                textAtlasPromise = null;
            });
        return textAtlasPromise;
    }
    window.SOW_loadTextAtlases = loadTextAtlases;

    // Arabic shaping font: the engine asks for it the first time a name contains Arabic, so
    // nobody else downloads it. The engine takes the bytes from SOW_ARABIC_FONT.
    const ARABIC_FONT_PATH = "/gameplay/text/noto-sans-arabic-regular.ttf";
    let arabicFontPromise: Promise<void> | null = null;
    let arabicFontFailedAt = 0;

    function loadArabicFont() {
        if (arabicFontPromise) return arabicFontPromise;
        if (Date.now() - arabicFontFailedAt < TEXT_ATLAS_RETRY_MS) return Promise.resolve();
        arabicFontPromise = fetch(textAtlasUrl(ARABIC_FONT_PATH))
            .then(function (response) {
                if (!response.ok) throw new Error(ARABIC_FONT_PATH + " returned " + response.status);
                return response.arrayBuffer();
            })
            .then(function (bytes) {
                window.SOW_ARABIC_FONT = bytes;
            })
            .catch(function (error) {
                console.error("[SOW] Arabic font could not be loaded:", error);
                arabicFontFailedAt = Date.now();
            })
            .finally(function () {
                arabicFontPromise = null;
            });
        return arabicFontPromise;
    }
    window.SOW_loadArabicFont = loadArabicFont;
    window.SOW_initWebLoader = initWebLoader;
    window.SOW_refreshWebLoaderText = refreshLoaderText;
    window.SOW_leaderArtUrl = leaderArtUrl;
    window.SOW_prepareLeaderArt = prepareLeaderArt;
    window.SOW_warmLeaderArt = warmLeaderArt;
    window.SOW_showHeroLoader = showHeroLoader;
    window.SOW_releaseHeroLoader = releaseHeroLoader;
    window.SOW_assetUrl = assetUrl;
    window.addEventListener("sow:locale-change", () => {
        refreshLoaderText();
    });
    window.SOW_syncWebLoader = sync;

    // Game shell (play subdomain / portal): #web-loader in index.html auto-starts.
    if (document.getElementById("web-loader")) {
        if (document.readyState === "loading") {
            document.addEventListener("DOMContentLoaded", initWebLoader);
        } else {
            initWebLoader();
        }
    }
})();
