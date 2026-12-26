package soulguard.example;

import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.plugin.java.JavaPlugin;
import org.openbukkit.apis.Data;
import org.openbukkit.apis.PluginApi;
import org.openbukkit.apis.PluginApis;
import org.openbukkit.apis.PluginCallException;

/**
 * Uses SoulGuard from Java: the fields are those of {@code docs/api.md}. It hears who comes and goes,
 * what becomes of regions and which fights they refuse, and lets nobody into the region it guards.
 *
 * <p>{@code /doorman} does one thing and logs what came of it: {@code guard <region>}, {@code fights
 * <true|false>}, {@code may <x,y,z> <flag,flag|-> [owner|member|stranger|<uuid>|<x,y,z>]}, {@code many
 * <places>}, {@code make <region>}, {@code look <region> <value>}, {@code swap <region> <flag> <text>
 * <version>}, {@code saved <region> <value> <version>}, {@code cost <calls>}.
 */
public final class Doorman extends JavaPlugin {
    private static final String WORLD = "minecraft:overworld";
    private PluginApi soulGuard;
    private String guarded = "";
    private boolean fights;

    @Override
    public void onEnable() {
        PluginApis apis = PluginApis.of(this);
        soulGuard = apis.find("soulguard", 1, 2);
        // The names that end in -fields: those without it say the same as lines of text, which Java
        // plugins do not hear.
        apis.on("soulguard:region-fields", event -> {
            Object region = event.data().get("region");
            say("hears: " + event.data().text("change") + " "
                    + (region instanceof Data data ? data.text("name") + " " + data.fields().get("flags") : "all"));
        });
        apis.on("soulguard:cross-fields", event -> {
            if (event.data().list("entered").contains(guarded)) {
                event.setCancelled(true);
                say("keeps " + event.data().uuid("player") + " out of " + guarded);
            }
        });
        apis.on("soulguard:crossed-fields", event -> say("hears: into " + event.data().list("entered")
                + ", out of " + event.data().list("left") + ", " + event.data().text("way")
                + " to " + event.data().list("to")));
        apis.on("soulguard:saved", event -> say("hears: " + event.data().text("world") + " is saved: "
                + event.data().get("saved") + " " + event.data().get("text")));
        apis.on("soulguard:pvp-fields", event -> {
            event.setCancelled(fights);
            say("hears: a fight in " + event.data().text("region") + ", permitted: " + fights);
        });
    }

    @Override
    public boolean onCommand(CommandSender sender, Command command, String label, String[] words) {
        String deed = words.length > 0 ? words[0] : "many";
        String what = words.length > 1 ? words[1] : "";
        try {
            say(deed + ": " + switch (deed) {
                case "guard" -> guarded = what;
                case "fights" -> fights = Boolean.parseBoolean(what);
                case "may" -> soulGuard.call("flags.test",
                        test(words[2], words.length > 3 ? words[3] : "stranger").with("at", block(what)));
                case "many" -> many(Integer.parseInt(what));
                case "make" -> soulGuard.call("regions.change", new Data().with("world", WORLD)
                        .with("changes", List.of(new Data().with("name", what).with("do", "make"))));
                case "look" -> version(what, words[2]);
                case "swap" -> swap(what, words[2], words[3], words[4]);
                case "saved" -> soulGuard.call("regions.saved", new Data().with("world", WORLD)
                        .with("regions", List.of(new Data().with("name", what)
                                .with("versions", new Data().with(words[2], words[3])))));
                case "cost" -> cost(Integer.parseInt(what));
                default -> "?";
            });
        } catch (PluginCallException failed) {
            say(deed + ": " + failed.code() + ", " + failed.getMessage());
        }
        return true;
    }

    /** What is asked about somebody: a player, a kind of people, or whatever is at a block. */
    private static Data test(String flags, String who) {
        Data test = new Data().with("world", WORLD);
        if (!flags.equals("-")) {
            test.with("flags", List.of(flags.split(",")));
        }
        if (who.contains(",")) {
            return test.with("from", block(who));
        }
        return who.length() == 36 ? test.with("player", UUID.fromString(who)) : test.with("standing", who);
    }

    /** The version of one value of a region; {@code none} if there is no such value. */
    private String version(String region, String value) {
        Data answer = soulGuard.call("region.get",
                new Data().with("world", WORLD).with("name", region).with("versions", true));
        Object versions = answer.get("versions");
        Object version = versions instanceof Data all ? all.get(value) : null;
        return version == null ? "none" : version.toString();
    }

    /** Sets a flag, but only if nobody has changed it since this version of it was read. */
    private String swap(String region, String flag, String text, String seen) {
        Data change = new Data().with("name", region).with("do", "set")
                .with("flags", new Data().with(flag, text))
                .with("expects", new Data().with("flags." + flag, seen));
        Data answer = soulGuard.call("regions.change",
                new Data().with("world", WORLD).with("versions", true).with("changes", List.of(change)));
        if (answer.get("refused") == null) {
            return "changed, now " + answer.list("regions");
        }
        return "refused, " + answer.text("refused") + " " + answer.list("conflicts");
    }

    private static List<Integer> block(String text) {
        List<Integer> block = new ArrayList<>();
        for (String number : text.split(",")) {
            block.add(Integer.valueOf(number));
        }
        return block;
    }

    private Data row(int count) {
        List<List<Integer>> places = new ArrayList<>();
        for (int x = 0; x < count; x++) {
            places.add(List.of(x, 71, 1));
        }
        return test("chest-access", "stranger").with("places", places);
    }

    private String many(int count) {
        Data answer = soulGuard.call("flags.test", row(count));
        if (answer.get("refused") != null) {
            return "SoulGuard refuses, " + answer.text("refused") + ": " + answer.text("text");
        }
        List<?> allowed = answer.list("places");
        return allowed.size() + " places, allowed at " + allowed.stream().filter(Boolean.TRUE::equals).count();
    }

    private String cost(int calls) {
        Data one = test("chest-access", "stranger").with("at", block("1,71,1"));
        Data thousand = row(1000);
        return time(calls, one) + " for one place, " + time(calls / 100, thousand) + " for 1000";
    }

    /** The best of ten rounds. */
    private String time(int calls, Data asked) {
        long best = Long.MAX_VALUE;
        for (int round = 0; round < 10; round++) {
            long start = System.nanoTime();
            for (int call = 0; call < calls; call++) {
                soulGuard.call("flags.test", asked);
            }
            best = Math.min(best, (System.nanoTime() - start) / Math.max(calls, 1));
        }
        return String.format("%.1f µs", best / 1000.0);
    }

    private void say(String text) {
        getLogger().info("doorman " + text);
    }
}
