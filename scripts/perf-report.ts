#!/usr/bin/env bun

import { readFileSync } from "node:fs";
import { itemAt, lastItem } from "../src/lib/item-at.js";
import type { PerfSample } from "../src/lib/perf.js";
import { groupSamples } from "../src/lib/perf-stats.js";

const DEFAULT_FILE = "/tmp/trunk-perf/samples.jsonl";

function arg(name: string): string | null {
	const index = process.argv.indexOf(`--${name}`);
	return index === -1 ? null : (process.argv[index + 1] ?? null);
}

function readSamples(path: string): PerfSample[] {
	return readFileSync(path, "utf8")
		.split("\n")
		.filter((line) => line.trim() !== "")
		.map((line): PerfSample => JSON.parse(line));
}

function ms(value: number): string {
	return value.toFixed(1);
}

function describe(attributes: PerfSample["attributes"]): string {
	if (!attributes) return "";

	return Object.entries(attributes)
		.map(([key, value]) => `${key}=${value}`)
		.join(" ");
}

function table(rows: readonly (readonly string[])[]): string {
	const widths = itemAt(rows, 0).map((_, column) =>
		Math.max(...rows.map((row) => itemAt(row, column).length)),
	);

	return rows
		.map((row) =>
			row
				.map((cell, column) => {
					const width = itemAt(widths, column);
					return column === 0 ? cell.padEnd(width) : cell.padStart(width);
				})
				.join("  "),
		)
		.join("\n");
}

const file = arg("file") ?? DEFAULT_FILE;
const over = arg("over");

let samples: PerfSample[];
try {
	samples = readSamples(file);
} catch {
	console.error(
		`no samples at ${file}. Run \`just perf\` and exercise the app`,
	);
	process.exit(1);
}

if (samples.length === 0) {
	console.error(`${file} is empty. Exercise the app, then rerun`);
	process.exit(1);
}

const groups = groupSamples(samples);
const span = lastItem(samples).at - itemAt(samples, 0).at;

console.log(
	`${samples.length} samples over ${(span / 1000).toFixed(1)}s from ${file}\n`,
);
console.log(
	table([
		[
			"operation",
			"kind",
			"n",
			"mean",
			"p50",
			"p90",
			"p95",
			"p99",
			"max",
			"total",
		],
		...groups.map((group) => [
			group.name,
			group.kind,
			String(group.summary.count),
			ms(group.summary.mean),
			ms(group.summary.p50),
			ms(group.summary.p90),
			ms(group.summary.p95),
			ms(group.summary.p99),
			ms(group.summary.max),
			ms(group.total),
		]),
	]),
);

if (over !== null) {
	const threshold = Number(over);
	const worst = samples.filter((sample) => sample.ms >= threshold);

	console.log(
		`\n${worst.length} samples at or over ${threshold}ms, in order:\n`,
	);
	console.log(
		table([
			["operation", "kind", "ms", "at", "attributes"],
			...worst.map((sample) => [
				sample.name,
				sample.kind,
				ms(sample.ms),
				new Date(sample.at).toISOString().slice(11, 23),
				describe(sample.attributes),
			]),
		]),
	);
}
