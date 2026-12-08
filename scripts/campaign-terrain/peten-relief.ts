#!/usr/bin/env bun
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { noise, smoothstep, type PetenRoster } from "./bital.ts";

// Author one native map height/land sample per tile. The runtime map uses map.bin
// and the shared relief shader; this source is never loaded as a ground texture.
const WIDTH = 1600;
const HEIGHT = 900;
const outputDir = join(import.meta.dir, "../../assets/maps/_sources/peten_relief");
const mapDir = join(import.meta.dir, "../../assets/maps/peten_relief");
const roster: PetenRoster = JSON.parse(
    readFileSync(join(import.meta.dir, "../../assets/campaign/six_sky_maya_02.json"), "utf8"),
);

type Point = readonly [number, number];
type Ridge = readonly [number, number, number, number, number, number];
type Lake = readonly [number, number, number, number, number];

const startPoints: Point[] = [
    roster.player_spawn,
    ...roster.factions.map(({ x, y }) => [x, y] as const),
];

// Low limestone ridges and upland chains frame the Petén basin without cutting
// the short opening route between Naranjo and B'ital.
const ridges: Ridge[] = [
    [60, 180, 460, 90, 8, 34],
    [15, 430, 220, 285, 7, 30],
    [120, 610, 420, 360, 10, 40],
    [400, 485, 565, 655, 7, 35],
    [580, 170, 980, 115, 8, 38],
    [895, 120, 1080, 220, 7, 31],
    [1110, 100, 1490, 305, 11, 48],
    [960, 390, 1080, 590, 8, 38],
    [1070, 600, 1460, 820, 10, 54],
    [1180, 500, 1490, 430, 8, 46],
    [1410, 335, 1560, 590, 7, 32],
    [380, 790, 710, 850, 7, 43],
];

const peaks: readonly [number, number, number, number][] = [
    [230, 330, 10, 54],
    [305, 120, 9, 42],
    [465, 205, 8, 44],
    [540, 700, 9, 50],
    [760, 170, 8, 41],
    [1040, 330, 8, 46],
    [1150, 485, 9, 46],
    [1370, 530, 11, 52],
    [1350, 745, 9, 48],
];

const lakes: Lake[] = [
    [1270, 270, 120, 74, 3],
    [1050, 735, 145, 68, 11],
    [245, 675, 74, 49, 23],
    [1470, 140, 48, 36, 31],
];

const rivers: readonly Point[][] = [
    [[0, 190], [210, 215], [430, 180], [650, 208], [860, 176], [1080, 208], [1170, 245]],
    [[205, 865], [450, 830], [665, 850], [850, 805], [950, 765]],
];

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));

function fbm(x: number, y: number): number {
    return (
        noise(x, y) * 0.48 +
        noise(x * 2.07 + 17, y * 2.07 - 11) * 0.27 +
        noise(x * 4.31 - 29, y * 4.31 + 23) * 0.16 +
        noise(x * 8.17 + 41, y * 8.17 + 7) * 0.09
    );
}

function segmentDistance(x: number, y: number, a: Point, b: Point): number {
    const dx = b[0] - a[0];
    const dy = b[1] - a[1];
    const lengthSquared = dx * dx + dy * dy;
    const t = lengthSquared ? clamp(((x - a[0]) * dx + (y - a[1]) * dy) / lengthSquared, 0, 1) : 0;
    return Math.hypot(x - a[0] - t * dx, y - a[1] - t * dy);
}

function pathDistance(x: number, y: number, points: readonly Point[]): number {
    let distance = Infinity;
    for (let i = 1; i < points.length; i++) {
        distance = Math.min(distance, segmentDistance(x, y, points[i - 1], points[i]));
    }
    return distance;
}

function waterAt(x: number, y: number): boolean {
    const warp = (fbm(x / 155, y / 120) - 0.5) * 0.12;
    for (const [cx, cy, rx, ry, salt] of lakes) {
        const edge = (fbm(x / 40 + salt, y / 31 - salt) - 0.5) * 0.18;
        const d = ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2;
        if (d < 1 + edge + warp) return true;
    }
    for (let i = 0; i < rivers.length; i++) {
        const distance = pathDistance(x, y, rivers[i]);
        const bank = 2.7 + fbm(x / 38 + i * 17, y / 34 - i * 9) * 1.8;
        if (distance < bank) return true;
    }
    return false;
}

function elevationAt(x: number, y: number): number {
    const broad = fbm(x / 520 + 5, y / 330 - 3);
    const rolling = fbm(x / 205 + 23, y / 142 + 19);
    const fine = fbm(x / 75 - 31, y / 55 + 37);
    const detail = noise(x / 22 + 59, y / 19 - 47);
    const nearestStart = Math.min(...startPoints.map(([sx, sy]) => Math.hypot(x - sx, y - sy)));
    const reliefMask = smoothstep(38, 108, nearestStart);
    const brokenKarst = smoothstep(0.45, 0.82, fbm(x / 112 + 71, y / 86 - 53));
    let elevation = 2.6 + broad * 3.6 + rolling * 3.7 + fine * 2.8 + detail * 1.8;
    elevation += reliefMask * brokenKarst * (3.0 + fine * 4.0);

    for (const [x1, y1, x2, y2, rise, width] of ridges) {
        const warpedX = x + (broad - 0.5) * 17;
        const warpedY = y + (rolling - 0.5) * 15;
        const distance = segmentDistance(warpedX, warpedY, [x1, y1], [x2, y2]);
        const roughness = 0.78 + fine * 0.32;
        elevation += reliefMask * rise * Math.exp(-((distance / width) ** 2) * 1.55) * roughness;
    }

    for (const [cx, cy, rise, radius] of peaks) {
        const distance = Math.hypot((x - cx) * 0.91, y - cy);
        elevation += reliefMask * rise * Math.exp(-((distance / radius) ** 2) * 1.65) * (0.76 + detail * 0.4);
    }

    // Depressions soften the broad ridges into the low, broken karst relief of Petén.
    const basin = Math.max(
        Math.exp(-(((x - 790) / 300) ** 2 + ((y - 450) / 195) ** 2) * 1.25),
        Math.exp(-(((x - 970) / 175) ** 2 + ((y - 680) / 120) ** 2) * 1.4),
    );
    elevation -= basin * (1.0 + fine * 1.7);
    return Math.round(clamp(elevation, 1, 29));
}

for (const [x, y] of startPoints) {
    if (waterAt(x + 0.5, y + 0.5)) throw new Error(`A scripted faction spawn is on water at ${x},${y}`);
}

mkdirSync(outputDir, { recursive: true });
mkdirSync(mapDir, { recursive: true });
writeFileSync(join(outputDir, "info.json"), JSON.stringify({ name: "Petén Lowlands", multiplayer_frequency: 0 }, null, 2) + "\n");

const pixels = Buffer.allocUnsafe(WIDTH * HEIGHT * 3);
for (let y = 0; y < HEIGHT; y++) {
    for (let x = 0; x < WIDTH; x++) {
        const offset = (y * WIDTH + x) * 3;
        const wet = waterAt(x + 0.5, y + 0.5);
        pixels[offset] = 190;
        pixels[offset + 1] = 220;
        pixels[offset + 2] = wet ? 106 : 140 + elevationAt(x + 0.5, y + 0.5) * 2;
    }
}

const ppm = Buffer.concat([Buffer.from(`P6\n${WIDTH} ${HEIGHT}\n255\n`), pixels]);
const imagePath = join(outputDir, "image.png");
const encoded = Bun.spawnSync(["magick", "ppm:-", "-strip", `PNG24:${imagePath}`], {
    stdin: ppm,
    stderr: "inherit",
});
if (!encoded.success) throw new Error(`ImageMagick could not write the map source (${encoded.exitCode})`);

console.log(`Generated native Petén relief source ${WIDTH}x${HEIGHT}: ${imagePath}`);
