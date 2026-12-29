import type { RevSpec } from "../command-arguments.js";
import { plural } from "../plural.js";
import IMAGE_TYPES from "./image-types.json";

const SIZE_UNITS = ["KB", "MB", "GB", "TB"];

/** The asset protocol serves only the extensions in the shared table with an
 *  image type, and nosniff keeps the webview from drawing anything it serves as
 *  octet-stream. */
export function isImagePath(path: string): boolean {
	const dot = path.lastIndexOf(".");
	if (dot === -1) return false;

	return Object.hasOwn(IMAGE_TYPES, path.slice(dot + 1).toLowerCase());
}

/** As Finder writes one, in decimal units. */
export function formatSize(bytes: number): string {
	if (bytes < 1000) return plural(bytes, "byte");

	let value = bytes / 1000;
	let unit = 0;
	while (inThreeDigits(value) >= 1000 && unit < SIZE_UNITS.length - 1) {
		value /= 1000;
		unit += 1;
	}

	return `${inThreeDigits(value)} ${SIZE_UNITS[unit]}`;
}

function inThreeDigits(value: number): number {
	const DIGITS = 3;

	return Number(value.toPrecision(DIGITS));
}

function revToken(rev: RevSpec): string {
	switch (rev.type) {
		case "workingTree":
			return "working-tree";
		case "index":
			return "index";
		case "head":
			return "head";
		case "empty":
			return "empty";
		case "commit":
			return `commit-${rev.oid}`;
	}
}

/** A rev that moves carries the version, which names the content where it is
 *  known, so the webview draws the copy it cached only when that copy is the
 *  content asked for. */
export function assetUrl(asset: {
	repo: string;
	rev: RevSpec;
	path: string;
	version: string | number;
}): string {
	const { repo, rev, path, version } = asset;
	const url = `trunk-asset://asset/?repo=${encodeURIComponent(repo)}&rev=${encodeURIComponent(revToken(rev))}&path=${encodeURIComponent(path)}`;
	const moves = rev.type !== "commit" && rev.type !== "empty";

	return moves ? `${url}&v=${version}` : url;
}
