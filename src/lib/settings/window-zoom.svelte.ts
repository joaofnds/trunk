import { getCurrentWebview } from "@tauri-apps/api/webview";
import { onMount } from "svelte";
import { safeInvoke } from "../invoke.js";
import { showToast } from "../toast.svelte.js";
import { LoadedPreference } from "./loaded-preference.svelte.js";
import { preference } from "./preferences.js";
import { savedNumber } from "./saved-values.js";

const zoomPreference = preference("zoom_level", (saved) =>
	savedNumber(saved, 1),
);
const STEP = 0.1;
const SMALLEST = 0.5;
const LARGEST = 3;

/** How large the window draws its page. Construct during component
 *  initialisation. */
export class WindowZoom {
	readonly #level = new LoadedPreference(1);

	constructor() {
		onMount(() =>
			this.#level.load(zoomPreference.read, () =>
				showToast("Could not load the zoom level", "error"),
			),
		);
		// macOS draws the traffic lights at a fixed size, so the backend centers
		// them again in a top bar the zoom made taller.
		$effect(() => {
			void getCurrentWebview()
				.setZoom(this.level)
				.catch(() => showToast("Could not change the zoom", "error"));
			void safeInvoke("set_traffic_light_zoom", { zoom: this.level }).catch(
				(error) =>
					console.error(
						"Moving the traffic lights with the zoom failed",
						error,
					),
			);
		});
	}

	get level(): number {
		return this.#level.value;
	}

	enlarge(): void {
		this.#choose(Math.min(LARGEST, this.level + STEP));
	}

	shrink(): void {
		this.#choose(Math.max(SMALLEST, this.level - STEP));
	}

	reset(): void {
		this.#choose(1);
	}

	#choose(level: number): void {
		// Adding tenths leaves a fraction behind, as 1.1 + 0.1 does.
		const rounded = Number(level.toFixed(1));
		this.#level.choose(rounded);
		void zoomPreference
			.save(rounded)
			.catch(() => showToast("Could not save the zoom level", "error"));
	}
}
