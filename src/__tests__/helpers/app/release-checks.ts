import { repliesShown } from "../replies-shown.js";
import type { UpdatingApp } from "./updating-app.js";

export async function startApp(app: UpdatingApp): Promise<void> {
	app.start();
	await repliesShown();
}
