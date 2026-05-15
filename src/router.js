import { createRouter, createWebHashHistory } from "vue-router";
import ServerList from "./views/ServerList.vue";
import ServerDashboard from "./views/ServerDashboard.vue";

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", name: "servers", component: ServerList },
    {
      path: "/server/:id",
      name: "dashboard",
      component: ServerDashboard,
      props: true,
    },
  ],
});

export default router;
