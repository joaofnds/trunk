#!/usr/bin/env bun

import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import {
	bumpCargoLock,
	bumpCargoToml,
	bumpPackageJson,
	bumpTauriConf,
	currentVersion,
	ReleaseError,
	releaseBaseline,
	requireIncrement,
} from "./release.js";

const PACKAGE_JSON = "package.json";
const CARGO_TOML = "src-tauri/Cargo.toml";
const CARGO_LOCK = "src-tauri/Cargo.lock";
const TAURI_CONF = "src-tauri/tauri.conf.json";

const version = process.argv[2];

if (!version) {
	console.error("usage: bun run scripts/release-apply.ts <version>");
	process.exit(2);
}

try {
	const tauriConf = readFileSync(TAURI_CONF, "utf8");
	const tags = execFileSync("git", ["tag", "--list", "v*"], {
		encoding: "utf8",
	})
		.split("\n")
		.filter(Boolean);
	requireIncrement({
		current: releaseBaseline(currentVersion(tauriConf), tags),
		next: version,
	});

	writeFileSync(TAURI_CONF, bumpTauriConf(tauriConf, { version }));
	writeFileSync(
		PACKAGE_JSON,
		bumpPackageJson(readFileSync(PACKAGE_JSON, "utf8"), { version }),
	);
	writeFileSync(
		CARGO_TOML,
		bumpCargoToml(readFileSync(CARGO_TOML, "utf8"), { version }),
	);
	writeFileSync(
		CARGO_LOCK,
		bumpCargoLock(readFileSync(CARGO_LOCK, "utf8"), { version }),
	);
} catch (error) {
	if (error instanceof ReleaseError) {
		console.error(`release: ${error.message}`);
		process.exit(1);
	}

	throw error;
}
