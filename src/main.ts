import { startAppServices } from "./lib/app-services.js";
import { realScheduler } from "./lib/scheduler.js";
import { mountApp } from "./mount-app.js";

startAppServices();

if (import.meta.env.VITE_TRUNK_DRIVE === "1") void import("./drive.js");

mountApp(realScheduler);
