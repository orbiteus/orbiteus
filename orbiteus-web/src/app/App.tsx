import type { ReactNode } from "react";
import { Navigate, Route, Routes } from "react-router";

import { AppShell } from "@/components/layout/AppShell";
import { AuditPage } from "@/features/admin/AuditPage";
import { CompaniesPage } from "@/features/admin/CompaniesPage";
import { ConnectorsPage } from "@/features/admin/ConnectorsPage";
import { AccessPage } from "@/features/admin/AccessPage";
import { KernelListPage } from "@/features/admin/KernelListPage";
import { RulesPage } from "@/features/admin/RulesPage";
import { AssistantPage } from "@/features/assistant/AssistantPage";
import { ModulesPage } from "@/features/admin/ModulesPage";
import { SystemPage } from "@/features/admin/SystemPage";
import { TokensPage } from "@/features/admin/TokensPage";
import { UsersPage } from "@/features/admin/UsersPage";
import { ConsentPage } from "@/features/auth/ConsentPage";
import { ForgotPasswordPage } from "@/features/auth/ForgotPasswordPage";
import { LoginPage } from "@/features/auth/LoginPage";
import { ResetPasswordPage } from "@/features/auth/ResetPasswordPage";
import { DashboardPage } from "@/features/dashboard/DashboardPage";
import { InboundPage } from "@/features/inbound/routes/InboundPage";
import { KnowledgePage } from "@/features/knowledge/KnowledgePage";
import { PortalPage, ShareLandingPage } from "@/features/portal/PortalPage";
import { LanguagesPage } from "@/features/settings/LanguagesPage";
import { SecurityPage } from "@/features/settings/SecurityPage";
import { WelcomePage } from "@/features/welcome/WelcomePage";
import { isAdmin, useMe } from "@/lib/auth";

function AdminOnly({ children }: { children: ReactNode }) {
  const me = useMe();
  if (me.isLoading) return null;
  if (!isAdmin(me.data)) return <Navigate to="/" replace />;
  return children;
}

export function App() {
  return (
    <Routes>
      <Route path="/login" element={<LoginPage />} />
      <Route path="/forgot-password" element={<ForgotPasswordPage />} />
      <Route path="/reset/:token" element={<ResetPasswordPage />} />
      <Route path="/s/:token" element={<ShareLandingPage />} />
      <Route path="/portal" element={<PortalPage />} />
      <Route path="/welcome" element={<WelcomePage />} />
      <Route path="/oauth/consent" element={<ConsentPage />} />
      <Route element={<AppShell />}>
        <Route path="/" element={<DashboardPage />} />
        <Route path="/inbound" element={<InboundPage />} />
        <Route path="/knowledge" element={<KnowledgePage />} />
        <Route path="/settings/security" element={<SecurityPage />} />
        <Route path="/settings/languages" element={<LanguagesPage />} />
        <Route path="/assistant" element={<AssistantPage />} />
        <Route
          path="/admin/companies"
          element={
            <AdminOnly>
              <CompaniesPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/users"
          element={
            <AdminOnly>
              <UsersPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/modules"
          element={
            <AdminOnly>
              <ModulesPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/tokens"
          element={
            <AdminOnly>
              <TokensPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/connectors"
          element={
            <AdminOnly>
              <ConnectorsPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/audit"
          element={
            <AdminOnly>
              <AuditPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/system"
          element={
            <AdminOnly>
              <SystemPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/ai"
          element={<KernelListPage title="AI Integration" path="/api/v2/admin/ai/credentials" />}
        />
        <Route path="/admin/agents" element={<KernelListPage title="Agents" path="/api/v2/agents" />} />
        <Route
          path="/admin/agent-runs"
          element={<KernelListPage title="Agent runs" path="/api/v2/agent-runs" />}
        />
        <Route
          path="/admin/roles"
          element={<KernelListPage title="Roles" path="/api/v2/admin/roles" />}
        />
        <Route path="/admin/access" element={<AccessPage />} />
        <Route path="/admin/mail" element={<KernelListPage title="Mail" path="/api/v2/admin/mail" />} />
        <Route
          path="/admin/webhooks"
          element={<KernelListPage title="Webhooks" path="/api/v2/admin/webhooks" />}
        />
        <Route
          path="/admin/attachments"
          element={<KernelListPage title="Attachments" path="/api/v2/admin/attachments" />}
        />
        <Route
          path="/admin/objects"
          element={<KernelListPage title="Models" path="/api/v2/schema/objects" />}
        />
        <Route path="/admin/rules" element={<RulesPage />} />
        <Route
          path="/admin/parameters"
          element={<KernelListPage title="Parameters" path="/api/v2/admin/settings" />}
        />
        <Route
          path="/admin/sequences"
          element={<KernelListPage title="Sequences" path="/api/v2/admin/sequences" />}
        />
      </Route>
      <Route path="*" element={<Navigate to="/" replace />} />
    </Routes>
  );
}
