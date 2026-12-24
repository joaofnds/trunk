import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { realScheduler, SCHEDULER } from "./lib/scheduler.js";

/** Draws the application in the page's `#app`, on the page's own timers. */
export function mountApp(): void {
	const target = document.getElementById("app");
	if (!target) throw new Error("Missing #app element");

	mount(App, { target, context: new Map([[SCHEDULER, realScheduler]]) });
}
