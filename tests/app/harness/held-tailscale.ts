import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { tailscaleProgram } from "./host-environment.js";

/** Stands where a host looks for Tailscale, and answers nothing until it is
 *  released or its folder goes. */
export class HeldTailscale {
	readonly #asked: string;
	readonly #released: string;
	readonly #finished: string;

	constructor(home: string) {
		const program = tailscaleProgram(home);
		this.#asked = `${program}.pid`;
		this.#released = `${program}.released`;
		this.#finished = `${home}.finished`;

		writeFileSync(
			program,
			`#!/bin/sh\necho $$ > "${this.#asked}"\nwhile [ -d "${home}" ] && [ ! -e "${this.#released}" ]; do sleep 0.05; done\n: > "${this.#finished}"\n`,
			{ mode: 0o755 },
		);
	}

	/** Null until the host asks. */
	pid(): number | null {
		if (!existsSync(this.#asked)) return null;

		return Number(readFileSync(this.#asked, "utf8")) || null;
	}

	release(): void {
		writeFileSync(this.#released, "");
	}

	finished(): boolean {
		return existsSync(this.#finished);
	}
}
