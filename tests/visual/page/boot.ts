/**
 * Mounts the real application in the suite's browser, with `invoke` carried to
 * the host by the bindings `tests/visual/app-page.ts` exposes on the page. The
 * host never listens on a port, so nothing but this page can reach its command
 * set, the destructive commands included.
 */
import { startAppServices } from "../../../src/lib/app-services.js";
import { realScheduler } from "../../../src/lib/scheduler.js";
import { mountApp } from "../../../src/mount-app.js";
import { FakeClipboard } from "../../app/fakes/clipboard.js";
import { FakeDialog } from "../../app/fakes/dialog.js";
import { FakeMenu } from "../../app/fakes/menu.js";
import { FakeOpener } from "../../app/fakes/opener.js";
import { FakePath } from "../../app/fakes/path.js";
import { FakeWebview } from "../../app/fakes/webview.js";
import { FakeWindow } from "../../app/fakes/window.js";
import {
	type HostChannel,
	TauriInternals,
} from "../../app/harness/internals.js";
import "./bindings.js";
import { clickAndHoldTabs, measureGroupToggle } from "./group-toggle.js";
import { edgeMeetsCard, readRangeCards, readTail } from "./review-cards.js";

/** The day the relative dates on a page count from. */
const NOW = new Date("2026-09-01T00:00:00Z");

type EventHandler = (event: string, payload: unknown) => void;

class BindingHost implements HostChannel {
	async invoke<T>(
		cmd: string,
		args: unknown = {},
		onReply?: (value: T) => void,
	): Promise<T> {
		window.__trunkPending += 1;
		try {
			const value = (await window.__trunkInvoke(cmd, args)) as T;

			onReply?.(value);
			return value;
		} finally {
			window.__trunkPending -= 1;
		}
	}

	onEvent(handler: EventHandler): void {
		window.__trunkOnEvent(handler);
	}
}

async function boot(): Promise<void> {
	const internals = new TauriInternals(new BindingHost());
	window.__trunkMenu = new FakeMenu(internals);
	window.__trunkGroupToggle = {
		measure: measureGroupToggle,
		clickAndHoldTabs,
	};
	window.__trunkReviewCards = {
		read: readRangeCards,
		edgeMeets: edgeMeetsCard,
		tail: readTail,
	};
	internals.route([
		new FakeWindow(),
		new FakeWebview(),
		new FakePath(await window.__trunkHome()),
		window.__trunkMenu,
		new FakeDialog(),
		new FakeClipboard(),
		new FakeOpener(),
	]);
	internals.install();

	startAppServices();

	mountApp({ ...realScheduler, wallTimeMs: () => NOW.getTime() });
}

void boot();
