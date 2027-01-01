import { FakeClipboard } from "../fakes/clipboard.js";
import { FakeDialog } from "../fakes/dialog.js";
import { FakeMenu } from "../fakes/menu.js";
import { FakeOpener } from "../fakes/opener.js";
import { FakePath } from "../fakes/path.js";
import { FakeWebview } from "../fakes/webview.js";
import { FakeWindow } from "../fakes/window.js";
import type { TauriInternals } from "./internals.js";

export function routeFakes(internals: TauriInternals, home: string) {
	const fakes = {
		window: new FakeWindow(),
		webview: new FakeWebview(),
		path: new FakePath(home),
		menu: new FakeMenu(internals),
		dialog: new FakeDialog(),
		clipboard: new FakeClipboard(),
		opener: new FakeOpener(),
	};
	internals.route([...Object.values(fakes), fakes.menu.resourceHandles]);

	return fakes;
}
