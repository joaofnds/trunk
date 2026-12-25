import { DriveError } from "../client.js";

export async function refusalOf(pending: Promise<unknown>): Promise<string> {
	try {
		await pending;
		return "no failure";
	} catch (error) {
		return error instanceof DriveError ? error.message : `${error}`;
	}
}
