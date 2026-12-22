import { getCurrentWindow } from "@tauri-apps/api/window";
import { onMount } from "svelte";
import { listenWhileMounted } from "./app-event.js";

/** Whether the native window has the keyboard and fills the screen. Construct
 *  during component initialisation. */
export class WindowState {
	#focused = $state(false);
	#fullscreen = $state(false);

	constructor() {
		const native = getCurrentWindow();
		let focusHeard = false;

		listenWhileMounted<boolean>(
			(hear) => native.onFocusChanged(({ payload }) => hear(payload)),
			(focused) => {
				focusHeard = true;
				this.#focused = focused;
			},
			(error) => console.error("Listening for the window focus failed", error),
		);
		listenWhileMounted<void>(
			(hear) => native.onResized(() => hear()),
			() => void this.#readFullscreen(),
			(error) => console.error("Listening for the window size failed", error),
		);
		onMount(() => {
			void this.#readFullscreen();
			void native.isFocused().then((focused) => {
				if (!focusHeard) this.#focused = focused;
			});
		});

		// The stylesheet greys a selection while the window is in the background.
		$effect(() => {
			document.documentElement.toggleAttribute(
				"data-window-inactive",
				!this.#focused,
			);
		});
	}

	get focused(): boolean {
		return this.#focused;
	}

	get fullscreen(): boolean {
		return this.#fullscreen;
	}

	async #readFullscreen(): Promise<void> {
		this.#fullscreen = await getCurrentWindow().isFullscreen();
	}
}
