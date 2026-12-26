import { Stylesheet } from "../stylesheet.js";

export const COMMIT_LINK = Stylesheet.read("src/lib/review/comment-text.css")
	.rule("a.review-commit-link")
	.valueOf("color");
export const COMMIT_LINK_FOCUS = Stylesheet.read("src/app.css")
	.rule("a:focus-visible")
	.valueOf("outline")
	.replace(/^\d+px solid /, "");
