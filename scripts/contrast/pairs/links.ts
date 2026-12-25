import { Stylesheet } from "../stylesheet.js";

const app = Stylesheet.read("src/app.css");
const LINK = "a.review-commit-link";

export const COMMIT_LINK = app.rule(LINK).valueOf("color");
export const COMMIT_LINK_FOCUS = app
	.rule(`${LINK}:focus-visible`)
	.valueOf("outline")
	.replace(/^\d+px solid /, "");
