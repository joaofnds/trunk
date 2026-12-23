import { DriveError } from "../client.js";

/** What the instance refused `pending` with, or "no failure". */
export async function refusalOf(pending: Promise<unknown>): Promise<string> {
	try {
		await pending;
		return "no failure";
	} catch (error) {
		return error instanceof DriveError ? error.message : `${error}`;
	}
}
