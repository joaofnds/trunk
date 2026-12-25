import type { UpdateStatus } from "../../lib/command-replies.js";

export const NO_UPDATES: UpdateStatus = {
	phase: "manual",
	current_version: "1.0.0",
	version: null,
	notes: null,
	message: null,
	downloaded: 0,
	total: null,
	eligible: false,
	adopted: false,
};
