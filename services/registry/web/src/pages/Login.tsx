import { useState, type FormEvent } from "react";
import { Link, useNavigate } from "react-router-dom";
import { useAuth } from "../auth";
import { Button, Card, Input } from "../components/ui";
import { ErrorMsg, Field, linkClass } from "../ui";

export function Login() {
  const { login } = useAuth();
  const go = useNavigate();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<unknown>();
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    try { await login(email, password); go("/dashboard"); } catch (err) { setError(err); }
  };
  return (
    <section className="mx-auto mt-8 max-w-sm">
      <Card>
      <h1 className="mb-5 text-xl font-semibold tracking-tight">Log in</h1>
      <form onSubmit={submit}>
        <Field label="Email"><Input type="email" value={email} onChange={(e) => setEmail(e.target.value)} required /></Field>
        <Field label="Password"><Input type="password" value={password} onChange={(e) => setPassword(e.target.value)} required /></Field>
        <ErrorMsg error={error} />
        <Button type="submit" className="w-full">Log in</Button>
      </form>
      <p className="mt-4 text-center text-sm text-muted-foreground">No account? <Link to="/signup" className={linkClass}>Sign up</Link></p>
      </Card>
    </section>
  );
}
