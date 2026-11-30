// Compact totals shared by the account header, match results, and in-game HUD panels.
const UPPER_SUFFIXES = ["", "K", "M", "B", "T", "Q", "E"] as const;
const HUD_SUFFIXES = ["", "k", "M", "B", "T", "Q", "E"] as const;

function formatCompactWithSuffixes(
    abs: number,
    suffixes: readonly string[],
): string {
    let unit = Math.min(suffixes.length - 1, Math.floor(Math.log10(abs) / 3));
    let scaled = Math.round((abs / 1000 ** unit) * 10) / 10;
    if (scaled >= 1000 && unit < suffixes.length - 1) {
        unit += 1;
        scaled = Math.round((abs / 1000 ** unit) * 10) / 10;
    }
    return String(scaled) + suffixes[unit];
}

// Account balances are u64: through 18.4E, the label needs at most six glyphs (999.9K).
export function formatCompactNumber(value: number | string | null | undefined): string {
    const amount = Number(value);
    if (!Number.isFinite(amount) || amount <= 0) return "0";
    if (amount < 1000) return String(Math.round(amount));
    return formatCompactWithSuffixes(amount, UPPER_SUFFIXES);
}

/**
 * Formats an in-game HUD metric or gold price compactly: values >= 1000 use
 * lowercase `k` then `M`/`B`/`T` with up to 1 trimmed decimal (e.g. `4k`, `13.5k`, `1M`).
 */
export function formatCompactHudMetric(value: number | string | null | undefined): string {
    const amount = Number(value);
    if (!Number.isFinite(amount)) return "0";
    const abs = Math.abs(amount);
    if (abs < 1000) {
        const rounded = Math.round(amount * 10) / 10;
        return Object.is(rounded, -0) ? "0" : String(rounded);
    }
    const sign = amount < 0 ? "-" : "";
    return sign + formatCompactWithSuffixes(abs, HUD_SUFFIXES);
}
