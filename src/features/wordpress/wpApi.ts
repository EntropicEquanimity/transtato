import { invoke } from "@tauri-apps/api/core";
import type { PostPlan } from "./post";

export function wpCreatePost(plan: PostPlan): Promise<void> {
  return invoke("wp_create_post", { plan });
}
