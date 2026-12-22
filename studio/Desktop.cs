using System;
using System.IO;
using System.Text;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Linq;
using System.Windows.Forms;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Collections.Generic;
using System.Net;
using System.Net.NetworkInformation;
using System.Threading.Tasks;
using Microsoft.Web.WebView2.Core;
using Map=System.Collections.Generic.Dictionary<string,object>;

partial class Studio {
    Studio owner;
    string role,current="";
    Dictionary<string,Studio> apps=new Dictionary<string,Studio>();
    Tile board;
    string monitor="";
    HashSet<string> subscriptions=new HashSet<string>();
    Timer pulse=new Timer{Interval=10000};
    [DllImport("user32.dll")]static extern bool ReleaseCapture();
    [DllImport("user32.dll")]static extern IntPtr SendMessage(IntPtr h,int msg,IntPtr w,IntPtr l);
    static void MoveForm(Form f,int hit){
        ReleaseCapture();SendMessage(f.Handle,0xA1,new IntPtr(hit),IntPtr.Zero);
    }
    static GraphicsPath Rounded(Rectangle box,int radius){
        var path=new GraphicsPath();
        int d=Math.Max(1,Math.Min(radius*2,Math.Min(box.Width,box.Height)));
        path.AddArc(box.Left,box.Top,d,d,180,90);
        path.AddArc(box.Right-d,box.Top,d,d,270,90);
        path.AddArc(box.Right-d,box.Bottom-d,d,d,0,90);
        path.AddArc(box.Left,box.Bottom-d,d,d,90,90);
        path.CloseFigure();return path;
    }
    static void Round(Form f,int radius){
        if(f.Width<2||f.Height<2)return;
        using(var p=Rounded(f.ClientRectangle,radius))f.Region=new Region(p);
    }
    [DllImport("user32.dll")] static extern bool DestroyIcon(IntPtr h);
    static Icon AppIcon(string key){
        using(var bmp=new Bitmap(64,64))
        using(var gr=Graphics.FromImage(bmp))
        using(var pen=new SolidBrush(key=="study"?Color.FromArgb(120,94,214):key=="library"?Color.FromArgb(221,124,56):Color.FromArgb(35,149,192)))
        using(var box=Rounded(new Rectangle(1,1,62,62),16))
        using(var font=new Font("Segoe MDL2 Assets",36,GraphicsUnit.Pixel)){
            gr.SmoothingMode=SmoothingMode.AntiAlias;
            gr.FillPath(pen,box);
            var text=key=="study"?"":key=="library"?"":"";
            using(var format=new StringFormat{Alignment=StringAlignment.Center,LineAlignment=StringAlignment.Center})
                gr.DrawString(text,font,Brushes.White,new RectangleF(0,0,64,64),format);
            IntPtr h=bmp.GetHicon();
            try{return (Icon)Icon.FromHandle(h).Clone();}finally{DestroyIcon(h);}
        }
    }
    void SetupWindow(string key){
        Icon=AppIcon(key);
        role=key;
        Text=(key=="study"?"Modo Foco":key=="library"?"Biblioteca":"Widgets")+" · WindowsOS";
        FormBorderStyle=FormBorderStyle.None;
        var a=Screen.PrimaryScreen.WorkingArea;
        Size=new Size(Math.Min(a.Width-30,key=="study"?970:1100),Math.Min(a.Height-36,766));
        StartPosition=FormStartPosition.CenterScreen;
        BackColor=Color.FromArgb(17,19,26);
        Round(this,24);SizeChanged+=(s,e)=>Round(this,24);
        FormClosing+=(s,e)=>{
            if(e.CloseReason==CloseReason.UserClosing&&!quitting){
                e.Cancel=true;Hide();Wide();
            }
        };
        if(owner!=null){
            Controls.Add(view);
            Deactivate+=(s,e)=>{if(!IsDisposed)Post(new{op="deactivated"});};
        }else{
            pulse.Tick+=(s,e)=>{try{RefreshTools();}catch(Exception ex){Error(ex.Message);}};
        }
    }
    void OpenApp(string which){
        if(owner!=null){owner.OpenApp(which);return;}
        string key=which=="drafts"||which=="background"?"library":which;
        if(key!="library"&&key!="study"&&key!="widgets")return;
        Studio app=this;
        if(key!="widgets"&&!apps.TryGetValue(key,out app)){
            app=new Studio{owner=this,MinimumSize=new Size(710,510),page=which,Icon=Icon,clock=this.clock};
            apps[key]=app;
            app.SetupWindow(key);
            app.GameMode(game,gameScreen);
            if(test)app.Opacity=0;
            var unused=app.Handle;
            app.Start();return;
        }
        if(which=="background")return;
        app.page=which;
        if(!app.ready)return;
        app.Wide();app.WindowState=FormWindowState.Normal;app.Show();app.Activate();
        app.Post(new{op="open",page=which});
    }
    Rectangle WorkArea(){
        var screen=Screen.AllScreens.FirstOrDefault(s=>s.DeviceName==monitor)??Screen.PrimaryScreen;
        // Com a barra oculta, a mesa ainda deve ficar fora do critério de tela cheia.
        var area=screen.WorkingArea;
        if(area==screen.Bounds)area.Height=Math.Max(1,area.Height-5);
        return area;
    }
    void UpdateDesk(Map m){
        monitor=Str(m,"screen");
        if(!(bool)m["enabled"]){
            if(board!=null){var old=board;board=null;old.Close();}
            Subscribe(new string[0]);return;
        }
        pendingCovers=m;
        if(board==null){
            var t=new Tile(this,"__board",new Map{{"type","board"},{"title","Mesa"},{"layout",m}});
            board=t;
            t.FormClosed+=(s,e)=>{if(board==t){board=null;Subscribe(new string[0]);}};
            queuedLayout=null;
            t.LoadContent();
        }else{
            board.Bounds=WorkArea();
            if(board.IsReady)board.UpdateBoard(json.Serialize(m));
            else queuedLayout=json.Serialize(m);
        }
    }
    string queuedLayout;
    void Subscribe(string[] keys){
        if(subscriptions.SetEquals(keys))return;
        subscriptions=new HashSet<string>(keys);
        Console.WriteLine(json.Serialize(new{op="gallery",action="subscribe",keys}));
        pulse.Enabled=keys.Length!=0;
        if(!pulse.Enabled){lastSample=DateTime.UtcNow;return;}
        RefreshTools();
    }
    void BoardEvent(Map m){
        if(board==null||board.IsDisposed)return;
        var id=Str(m,"id");
        switch(Str(m,"op")){
        case "shapes":
            var region=new Region(Rectangle.Empty);
            var keys=new List<string>();
            foreach(var b in ((System.Collections.IEnumerable)m["boxes"]).OfType<Map>().Take(48)){
                var r=new Rectangle(Num(b,"x",0),Num(b,"y",0),Num(b,"w",0),Num(b,"h",0));
                if(r.Width<1||r.Height<1)continue;
                using(var p=Rounded(r,Num(b,"radius",20)))region.Union(p);
                keys.Add(Str(b,"id"));
            }
            board.Region=region;
            if(queuedLayout!=null){board.UpdateBoard(queuedLayout);queuedLayout=null;}
            if(!test&&ShouldShow(board)&&keys.Count>0&&!board.Visible)board.Show();
            Subscribe(keys.ToArray());
            if(pendingCovers!=null){SendCovers(pendingCovers);pendingCovers=null;}
            break;
        case "desk-change": Post(m);break;
        case "app":OpenApp(Str(m,"page"));break;
        case "native":case "gallery":HandleMsg(m);break;
        case "visit":Open(Str(m,"url"));break;
        case "mail":if(!test)Process.Start(new ProcessStartInfo("mailto:"){UseShellExecute=true});break;
        case "paste":
            string pasted="";
            try{if(Clipboard.ContainsText())pasted=String.Concat(Clipboard.GetText().Take(500));}catch(ExternalException){}
            board.UpdateBoard(json.Serialize(new{op="paste",text=pasted}));
            break;
        case "copy":Clipboard.SetText(Str(m,"text"));break;
        case "open-file":
            int i=Num(m,"index",-1);
            if(i>=0&&i<files.Count)Open(files[i]);break;
        case "pick-link":PickLink(m);break;
        case "run-link":RunLink(m);break;
        case "refresh":RefreshTools();break;
        case "options":
            var menu=new ContextMenuStrip{ShowImageMargin=false};
            foreach(var pair in new[]{new[]{"P","Pequeno"},new[]{"M","Médio"},new[]{"G","Grande"},new[]{"edit","Configurar"},new[]{"remove","Retirar da mesa"}}){
                var action=pair[0];
                menu.Items.Add(pair[1],null,(s,e)=>{
                    if(action=="edit")OpenApp("widgets");
                    Post(new{op="desk-change",id,action});
                });
            }
            menu.Closed+=(s,e)=>menu.Dispose();menu.Show(Cursor.Position);break;
        }
    }
    void PickCover(Map m){
        var id=Str(m,"id");
        if(test||(id!="games"&&id!="media"))return;
        using(var f=new OpenFileDialog{Title="Capa do atalho",Filter="Imagem|*.jpg;*.jpeg;*.png"}){
            if(f.ShowDialog(this)!=DialogResult.OK)return;
            if(new FileInfo(f.FileName).Length>12000000)throw new Exception("Escolha uma capa de até 12 MB.");
            using(var original=Image.FromFile(f.FileName)){
                int width=id=="games"?480:160,height=id=="games"?240:160;
                float zoom=Math.Max((float)width/original.Width,(float)height/original.Height);
                var key=Guid.NewGuid().ToString("N");
                using(var thumb=new Bitmap(width,height))
                using(var gr=Graphics.FromImage(thumb)){
                    gr.InterpolationMode=InterpolationMode.HighQualityBicubic;
                    float w=original.Width*zoom,h=original.Height*zoom;
                    gr.DrawImage(original,(width-w)/2,(height-h)/2,w,h);
                    var dir=Directory.CreateDirectory(Path.Combine(root,"covers"));
                    thumb.Save(Path.Combine(dir.FullName,key+".jpg"),System.Drawing.Imaging.ImageFormat.Jpeg);
                    Post(new{op="desk-change",action="cover",id,index=Num(m,"index",-1),key});
                }
            }
        }
    }
    void SendCovers(Map m){
        if(!m.ContainsKey("links"))return;
        foreach(var pair in (Map)m["links"]){
            if(pair.Key!="media"&&pair.Key!="games")continue;
            foreach(var link in ((System.Collections.IEnumerable)pair.Value).OfType<Map>()){
                var key=Str(link,"cover");
                Guid parsed;
                if(!Guid.TryParseExact(key,"N",out parsed))continue;
                var file=new FileInfo(Path.Combine(root,"covers",key+".jpg"));
                if(file.Exists&&file.Length<300000){
                    var url="data:image/jpeg;base64,"+Convert.ToBase64String(File.ReadAllBytes(file.FullName));
                    board.UpdateBoard(json.Serialize(new{op="art",key,url}));
                }
            }
        }
    }
    Map pendingCovers;
    void PickLink(Map m){
        string kind=Str(m,"id");
        if(test||!new[]{"games","shortcuts","media"}.Contains(kind))return;
        using(var f=new OpenFileDialog{Title="Escolha um aplicativo instalado ou um atalho",Filter="Aplicativos e atalhos|*.exe;*.lnk"}){
            if(f.ShowDialog()!=DialogResult.OK)return;
            Post(new{op="desk-change",action="link",id=kind,group=Str(m,"group"),path=f.FileName,name=Path.GetFileNameWithoutExtension(f.FileName)});
        }
    }
    void RunLink(Map m){
        // Only the local, user-selected launcher list is eligible. Imported JSON has no entries here.
        var d=json.Deserialize<Map>(current);
        if(!d.ContainsKey("desk"))return;
        var settings=(Map)d["desk"];if(!settings.ContainsKey("links"))return;
        var links=(Map)settings["links"];string key=Str(m,"id");
        if(!links.ContainsKey(key))return;
        var list=((System.Collections.IEnumerable)links[key]).OfType<Map>().ToArray();
        int n=Num(m,"index",-1);if(n<0||n>=list.Length)return;
        var path=Str(list[n],"path");
        if(Safe(path))Open(path);
        else if(!test)HandleMsg(new Map{{"op","open-app"},{"path",path}});
        if(key=="games"&&!test)Post(new{op="desk-change",action="recent",path});
    }

    [StructLayout(LayoutKind.Sequential)]struct Idle{public uint cbSize,dwTime;}
    [DllImport("user32.dll")]static extern bool GetLastInputInfo(ref Idle info);
    DateTime lastSample=DateTime.UtcNow;
    List<string> files=new List<string>();
    Dictionary<string,int> usage;
    object Sample(){
        string filename=Path.Combine(root,"desktop-time.json");
        if(usage==null){
            try{usage=json.Deserialize<Dictionary<string,int>>(Read(filename,40000));}catch{}
            if(usage==null)usage=new Dictionary<string,int>();
        }
        var now=DateTime.Now;
        var delta=(DateTime.UtcNow-lastSample).TotalSeconds;
        lastSample=DateTime.UtcNow;
        var idle=new Idle{cbSize=8};
        if(delta>=1&&delta<25&&GetLastInputInfo(ref idle)&&unchecked((uint)Environment.TickCount-idle.dwTime)<60000){
            string k=now.ToString("yyyyMMddHH");
            int old;usage.TryGetValue(k,out old);usage[k]=Math.Min(3600,old+(int)Math.Round(delta));
            usage=usage.Where(x=>String.CompareOrdinal(x.Key,now.AddDays(-7).ToString("yyyyMMddHH"))>=0).ToDictionary(x=>x.Key,x=>x.Value);
            Save(filename,json.Serialize(usage),false);
        }
        return new{day=Enumerable.Range(0,24).Select(h=>usage.Where(x=>x.Key==now.ToString("yyyyMMdd")+h.ToString("D2")).Sum(x=>x.Value)).ToArray(),
            week=Enumerable.Range(-6,7).Select(i=>usage.Where(x=>x.Key.StartsWith(now.AddDays(i).ToString("yyyyMMdd"))).Sum(x=>x.Value)).ToArray()};
    }
    DateTime nextMarket;
    object prices;
    bool fetching;
    static async Task<object> Quote(string ticker){
        bool fx=ticker.Contains("-");
        var token=ticker=="IBOV"?Environment.GetEnvironmentVariable("WINDOWS_OS_BRAPI_TOKEN"):null;
        if(ticker=="IBOV"&&String.IsNullOrWhiteSpace(token))return new{ticker,missingKey=true};
        string url=fx?"https://economia.awesomeapi.com.br/json/daily/"+ticker+"/15":"https://brapi.dev/api/quote/"+(ticker=="IBOV"?"%5EBVSP":ticker)+"?range=1mo&interval=1d";
        try{
            using(var client=new System.Net.Http.HttpClient{Timeout=TimeSpan.FromSeconds(9)}){
                client.MaxResponseContentBufferSize=300000;
                if(token!=null)client.DefaultRequestHeaders.Authorization=new System.Net.Http.Headers.AuthenticationHeaderValue("Bearer",token);
                var raw=await client.GetStringAsync(url);
                var parsed=json.DeserializeObject(raw);
                var series=fx?(object[])parsed:(object[])((Map)parsed)["results"];
                var row=(Map)series[0];
                var history=fx?series.Reverse():row.ContainsKey("historicalDataPrice")?((object[])row["historicalDataPrice"]).AsEnumerable():Enumerable.Empty<object>();
                return new{ticker,price=row[fx?"bid":"regularMarketPrice"],change=row[fx?"pctChange":"regularMarketChangePercent"],
                    values=history.OfType<Map>().Where(x=>x.ContainsKey(fx?"bid":"close")).Select(x=>x[fx?"bid":"close"]).ToArray()};
            }
        }catch{return new{ticker};}
    }
    async void Market(){
        if(fetching||DateTime.UtcNow<nextMarket||test)return;
        fetching=true;
        try{
            var result=await Task.WhenAll(new[]{"IBOV","PETR4","USD-BRL","VALE3","EUR-BRL","ITUB4","MGLU3"}.Select(Quote));
            prices=new{rows=result,at=DateTime.Now.ToString("HH:mm")};
            nextMarket=DateTime.UtcNow.AddMinutes(15);
            if(board!=null)board.UpdateBoard(json.Serialize(new{op="quotes",prices}));
        }catch{}finally{fetching=false;}
    }
    void RefreshTools(){
        if(board==null||test)return;
        var area=WorkArea();
        if(board.Bounds!=area){
            board.Bounds=area;
            if(board.IsReady)board.Visible=ShouldShow(board);
        }
        if(!ShouldShow(board)){lastSample=DateTime.UtcNow;return;}
        var m=new Map{{"op","tools"}};
        if(subscriptions.Contains("usage"))m["usage"]=Sample();else lastSample=DateTime.UtcNow;
        if(subscriptions.Contains("market")){Market();m["prices"]=prices;}
        if(subscriptions.Contains("storage")){
            var disk=new DriveInfo(Path.GetPathRoot(Environment.SystemDirectory));
            m["disk"]=new{free=disk.AvailableFreeSpace,total=disk.TotalSize,name=disk.Name};
        }
        if(subscriptions.Contains("network"))m["net"]=NetworkInterface.GetAllNetworkInterfaces()
            .Where(n=>n.OperationalStatus==OperationalStatus.Up&&n.NetworkInterfaceType!=NetworkInterfaceType.Loopback)
            .Select(n=>new{name=n.Name,type=n.NetworkInterfaceType.ToString(),speed=n.Speed}).Take(5).ToArray();
        if(subscriptions.Contains("downloads")||subscriptions.Contains("recent")){
            files.Clear();
            foreach(string kind in new[]{"downloads","recent"}){
                if(!subscriptions.Contains(kind))continue;
                var dir=kind=="downloads"?Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),"Downloads"):Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments);
                try{m[kind]=new DirectoryInfo(dir).EnumerateFiles().Where(f=>AllowedFile(f.Name)).OrderByDescending(f=>f.LastWriteTimeUtc).Take(8)
                    .Select(f=>{files.Add(f.FullName);return new{name=f.Name,index=files.Count-1};}).ToArray();}catch{m[kind]=new string[0];}
            }
        }
        if(m.Count>1)board.UpdateBoard(json.Serialize(m));
    }
    async Task TestDesk(){
        if(!test)return;
        var result=await view.CoreWebView2.ExecuteScriptAsync("testGallery()");
        if(result!="true")throw new Exception("Galeria "+result);
        for(int n=0;n<100&&(board==null||!board.IsReady||subscriptions.Count!=14);n++)await Task.Delay(75);
        if(board==null||subscriptions.Count!=14)throw new Exception("Cartões ativos "+subscriptions.Count);
        board.Opacity=0;
        board.Show();
        var core=board.Core;
        if(Environment.GetEnvironmentVariable("WINDOWSOS_QUOTES_TEST")=="1"){
            var series=await Task.WhenAll(new[]{"PETR4","USD-BRL","VALE3"}.Select(Quote));
            if(series.Any(q=>!json.Serialize(q).Contains("\"price\"")))throw new Exception("Consulta de cotação");
            board.UpdateBoard(json.Serialize(new{op="quotes",prices=new{rows=series,at=DateTime.Now.ToString("HH:mm")}}));
            Console.WriteLine("Cotações consultadas");
        }
        foreach(int width in new[]{1920,1366,1080}){
            board.Size=new Size(width,width==1920?1010:width==1366?700:1770);
            await Task.Delay(250);
            var check=await core.ExecuteScriptAsync("testBoard()");
            if(check!="true")throw new Exception("Mesa "+width+" "+check);
            await Task.Delay(280);
            using(var f=File.Create(Path.Combine(root,"mesa-"+width+".png")))await core.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png,f);
        }
        var pointCheck=await core.ExecuteScriptAsync("JSON.stringify(boxes.map(b=>[Math.round((b.x+b.w/2)*devicePixelRatio),Math.round((b.y+b.h/2)*devicePixelRatio)]))");
        foreach(var xy in json.Deserialize<int[][]>(json.Deserialize<string>(pointCheck))){
            if(!board.Region.IsVisible(xy[0],xy[1]))throw new Exception("Centro de cartão fora da área clicável");
        }
        if(board.Region.IsVisible(0,0))throw new Exception("Mesa bloqueia outros aplicativos");
        board.Hide();
        clock=json.Serialize(new{op="clock",time="14:09",paused=true,profile="Inglês",level=1,total=1500,minutes=20,sessions=1,status="Pausado"});
        OpenApp("library");OpenApp("study");
        for(int n=0;n<60&&apps.Values.Any(a=>!a.ready);n++)await Task.Delay(100);
        await Task.Delay(200);
        var lib=apps["library"];var focus=apps["study"];
        if(!lib.ready||!focus.ready||!lib.Visible||!focus.Visible||!Visible||focus.Handle==lib.Handle)
            throw new Exception("Janelas independentes");
        if(await focus.view.CoreWebView2.ExecuteScriptAsync("$('#time')?.textContent==='14:09'&&!!$('[data-a=resume]')&&!!$('#profile')&& !document.querySelector('aside [data-a=\"nav:widgets\"]')")!="true")
            throw new Exception("Sessão pausada ausente");
        if(await lib.view.CoreWebView2.ExecuteScriptAsync("!!$('#shelves')&&!!document.querySelector('aside [data-a=\"nav:drafts\"]')&& !document.querySelector('aside [data-a=\"nav:study\"]')")!="true")
            throw new Exception("Biblioteca e rascunhos");
        await lib.view.CoreWebView2.ExecuteScriptAsync("act('nav:drafts'); db.catalog.theme='light';save()");
        await focus.view.CoreWebView2.ExecuteScriptAsync("p().task='Teste independente';save()");
        await Task.Delay(250);
        if(await view.CoreWebView2.ExecuteScriptAsync("db.catalog.theme==='light'&&p().task==='Teste independente'")!="true")
            throw new Exception("Sincronização entre aplicativos");
        lib.Hide();if(!focus.Visible||!Visible)throw new Exception("Fechar só a biblioteca");
        focus.Hide();
    }
}
