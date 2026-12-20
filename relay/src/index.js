import { DurableObject } from "cloudflare:workers";
import { gateway, transact, errorResponse } from "./service.mjs";

export class Session extends DurableObject {
  async process(op) {
    const store = this.ctx.storage;
    try {
      if (op.kind === "create") await store.setAlarm(op.session.until);
      return store.transactionSync(() => transact((...args) => store.sql.exec(...args), op));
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
        return (await limiter.limit({ key })).success;
      },
      run: (id, op) => env.SESSIONS.getByName(id).process(op),
    });
  },
};
