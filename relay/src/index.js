import { DurableObject } from "cloudflare:workers";
import { gateway, transact, errorResponse } from "./service.mjs";

export class Session extends DurableObject {
  async process(op) {
    const store = this.ctx.storage;
    try {
      const res = store.transactionSync(() => transact((...args) => store.sql.exec(...args), op));
      if ((op.kind === "create" || op.kind === "update") && res.status === 200) {
        await store.setAlarm(op.kind === "create" ? op.session.until : op.until);
      }
      return res;
    } catch (err) {
      return errorResponse(err);
    }
  }
  async alarm() {
    await this.ctx.storage.deleteAll();
  }
}

export default {
  fetch(request, env) {
    return gateway(request, {
      origins: ["https://atatakeisi.github.io", "tauri://localhost"],
      publishKey: env.PUBLISH_KEY,
      limit: async (issue) => {
        const limiter = issue ? env.ISSUE_LIMIT : env.API_LIMIT;
        const key = request.headers.get("CF-Connecting-IP") || "unknown";
        return (await limiter.limit({ key: issue === "handover" ? "handover:" + key : key })).success;
      },
      run: (id, op) => env.SESSIONS.getByName(id).process(op),
    });
  },
};
