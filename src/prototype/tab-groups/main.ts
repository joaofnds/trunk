/**
 * Mounts the tab groups review alone, with the app's own stylesheet, so each
 * strip draws the tokens as the app does.
 */
import { mount } from "svelte";
import "../../app.css";
import TabGroupsReview from "./TabGroupsReview.svelte";

mount(TabGroupsReview, {
	target: document.getElementById("app") as HTMLElement,
});
