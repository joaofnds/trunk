import { type TauriFake, UnknownFakeCommand } from "./index.js";

const DEFAULT_ZOOM = 1;

/** Records what the application asked the webview to do; nothing it reports
 *  feeds back into the DOM, so the zoom it holds is a captured input. */
export class FakeWebview implements TauriFake {
	readonly plugin = "webview";
	private lastZoom = DEFAULT_ZOOM;
	private refusal: string | null = null;

	get zoom(): number {
		return this.lastZoom;
	}

	/** Has the webview refuse every zoom from now on. */
	refuseZoom(reason: string): void {
		this.refusal = reason;
	}

	reset(): void {
		this.lastZoom = DEFAULT_ZOOM;
		this.refusal = null;
	}

	answer(command: string, args: Record<string, unknown>): unknown {
		switch (command) {
			case "set_webview_zoom":
				if (this.refusal !== null) throw new Error(this.refusal);

				this.lastZoom = args.value as number;
				return null;
			default:
				throw new UnknownFakeCommand(this.plugin, command);
		}
	}
}
