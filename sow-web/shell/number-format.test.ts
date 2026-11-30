import { describe, expect, test } from "bun:test";
import { formatCompactHudMetric, formatCompactNumber } from "./number-format.ts";

describe("formatCompactHudMetric", () => {
    test("formats values under 1000 without k suffix", () => {
        expect(formatCompactHudMetric(0)).toBe("0");
        expect(formatCompactHudMetric(80)).toBe("80");
        expect(formatCompactHudMetric(750)).toBe("750");
        expect(formatCompactHudMetric(999)).toBe("999");
        expect(formatCompactHudMetric(12.34)).toBe("12.3");
        expect(formatCompactHudMetric(-0)).toBe("0");
    });

    test("formats thousand-scale gold prices with lowercase k and trims trailing .0", () => {
        expect(formatCompactHudMetric(1000)).toBe("1k");
        expect(formatCompactHudMetric(4000)).toBe("4k");
        expect(formatCompactHudMetric(10000)).toBe("10k");
        expect(formatCompactHudMetric(13500)).toBe("13.5k");
        expect(formatCompactHudMetric(100000)).toBe("100k");
        expect(formatCompactHudMetric(-4000)).toBe("-4k");
    });

    test("promotes rounded 1000k to 1M and formats millions with M", () => {
        expect(formatCompactHudMetric(999990)).toBe("1M");
        expect(formatCompactHudMetric(1000000)).toBe("1M");
        expect(formatCompactHudMetric(1500000)).toBe("1.5M");
    });
});

describe("formatCompactNumber", () => {
    test("preserves uppercase K/M formatting for account totals", () => {
        expect(formatCompactNumber(4000)).toBe("4K");
        expect(formatCompactNumber(13500)).toBe("13.5K");
        expect(formatCompactNumber(1000000)).toBe("1M");
    });
});
