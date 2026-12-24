import { setImmediate } from "node:timers/promises";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { messagesShown } from "../../__tests__/helpers/shown-toasts.js";
import type { TrunkError } from "../invoke.js";
import { chooseFont, loadFonts } from "./font-settings.js";
import { pageFonts, setPageFonts } from "./page-fonts.svelte.js";

const UNAVAILABLE: TrunkError = {
	code: "io_error",
	message: "the disk is full",
};

let host: RepositoryReadHost;

describe("font settings", () => {
	beforeEach(() => {
		host = new RepositoryReadHost();
		host.install();
	});

	afterEach(() => {
		host.dispose();
		setPageFonts({});
	});

	it("draws a chosen font at once", () => {
		chooseFont("text", "Charter");

		expect(pageFonts()).toEqual({ text: "Charter" });
	});

	it("draws every chosen font at the next launch", async () => {
		chooseFont("interface", "Inter");
		chooseFont("text", "Charter");
		chooseFont("monospace", "Hack");

		await relaunch();

		expect(pageFonts()).toEqual({
			interface: "Inter",
			text: "Charter",
			monospace: "Hack",
		});
	});

	it("draws the default at the next launch for a font set back to it", async () => {
		chooseFont("interface", "Inter");
		chooseFont("monospace", "Hack");
		chooseFont("interface", undefined);

		await relaunch();

		expect(pageFonts()).toEqual({ monospace: "Hack" });
	});

	it("keeps a font chosen before the saved ones are read", async () => {
		host.preferences.set("interface_font", "Inter");
		host.preferences.set("monospace_font", "Hack");
		const read = host.holdNextReply("prefs_get");
		const loaded = loadFonts();
		await read.entered;

		chooseFont("interface", undefined);
		read.release("Inter");
		await loaded;

		expect(pageFonts()).toEqual({ monospace: "Hack" });
	});

	it("draws the default for a saved value that names no font", async () => {
		host.preferences.set("interface_font", 13);
		host.preferences.set("text_font", "");
		host.preferences.set("monospace_font", "Hack");

		await loadFonts();

		expect(pageFonts()).toEqual({ monospace: "Hack" });
	});

	it("draws the defaults and says so when the saved fonts cannot be read", async () => {
		host.preferences.set("interface_font", "Inter");
		const read = host.holdNextReply("prefs_get");
		const loaded = loadFonts();

		read.reject(UNAVAILABLE);
		await loaded;

		expect(pageFonts()).toEqual({});
		expect(messagesShown()).toEqual(["Could not load your fonts"]);
	});

	it("keeps drawing a font it could not save and says so", async () => {
		const write = host.holdNextReply("prefs_set");
		chooseFont("interface", "Inter");
		await write.entered;

		write.reject(UNAVAILABLE);

		await vi.waitFor(() =>
			expect(messagesShown()).toEqual(["Could not save your fonts"]),
		);
		expect(pageFonts()).toEqual({ interface: "Inter" });
	});
});

async function relaunch(): Promise<void> {
	await setImmediate();
	setPageFonts({});
	await loadFonts();
}
