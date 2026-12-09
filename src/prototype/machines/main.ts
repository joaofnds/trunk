/**
 * Mounts the machines review alone, with the app's own stylesheet, so each
 * option draws the tokens as the app does.
 */
import { mount } from "svelte";
import "../../app.css";
import MachinesReview from "./MachinesReview.svelte";

mount(MachinesReview, {
	target: document.getElementById("app") as HTMLElement,
});
