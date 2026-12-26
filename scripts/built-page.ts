import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { JSDOM, VirtualConsole } from "jsdom";
import { build } from "vite";
import { onTestFinished, vi } from "vitest";

const SOURCES = {
	"index.html":
		'<html><head></head><body><div id="app"></div><button id="open">Open</button><script type="module" src="/main.js"></script></body></html>',
	"main.css": "#app { color: rgb(1, 2, 3); }",
	"main.js": `import "./main.css";
const target = document.getElementById("app");
target.textContent = "Ready";
document.body.dataset.starts = String(Number(document.body.dataset.starts ?? 0) + 1);
document.getElementById("open").addEventListener("click", async () => {
	const { open } = await import("./panel.js");
	open(target);
	window.dispatchEvent(new Event("panel-ready"));
});`,
	"panel.js": 'export function open(target) { target.textContent = "Panel"; }',
};

/** A small page built with the application's own build settings and loaded from disk. */
export class BuiltPage {
	private constructor(
		private readonly window: JSDOM["window"],
		readonly errors: readonly Error[],
	) {}

	static async loadedOnMac(): Promise<BuiltPage> {
		const root = await mkdtemp(join(tmpdir(), "trunk-startup-bundle-"));
		onTestFinished(() => rm(root, { recursive: true, force: true }));
		for (const [name, source] of Object.entries(SOURCES)) {
			await writeFile(join(root, name), source);
		}

		await buildForMac(root);

		return BuiltPage.load(join(root, "dist/index.html"));
	}

	private static async load(index: string): Promise<BuiltPage> {
		const errors: Error[] = [];
		const virtualConsole = new VirtualConsole();
		virtualConsole.on("jsdomError", (error) => errors.push(error));
		const html = await readFile(index, "utf8");
		const page = new JSDOM(html, {
			url: pathToFileURL(index).href,
			resources: "usable",
			runScripts: "dangerously",
			virtualConsole,
		});
		onTestFinished(() => page.window.close());
		await heard(page.window, "load");

		return new BuiltPage(page.window, errors);
	}

	get text(): string {
		return this.app.textContent;
	}

	get color(): string {
		return this.window.getComputedStyle(this.app).color;
	}

	get starts(): number {
		return Number(this.window.document.body.dataset.starts);
	}

	async openPanel(): Promise<void> {
		const opened = heard(this.window, "panel-ready");
		this.element("open").click();
		await opened;
	}

	private get app(): HTMLElement {
		return this.element("app");
	}

	private element(id: string): HTMLElement {
		const element = this.window.document.getElementById(id);
		if (!element) throw new Error(`the built page has no #${id}`);

		return element;
	}
}

async function buildForMac(root: string): Promise<void> {
	vi.stubEnv("TAURI_ENV_PLATFORM", "darwin");
	onTestFinished(() => {
		vi.unstubAllEnvs();
	});
	await build({
		configFile: resolve("vite.config.ts"),
		root,
		base: "./",
		logLevel: "silent",
	});
}

function heard(window: JSDOM["window"], event: string): Promise<void> {
	return new Promise((settle) => {
		window.addEventListener(event, () => settle(), { once: true });
	});
}
